//! The volume keys, taken by the island (Islet) before Windows sees them. See docs/superpowers/specs/2026-12-20-islet-bao-nhanh-va-dao-nghi-design.md.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, HHOOK, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::shellhost::appcmd::{Level, Outputs, PENDING_MS, VolumeAction, plan_volume};

/// The three keys: volume up, volume down, mute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Mute,
}

impl Key {
    pub fn from_vk(vk: u32) -> Option<Key> {
        match vk {
            0xAF => Some(Key::Up),
            0xAE => Some(Key::Down),
            0xAD => Some(Key::Mute),
            _ => None,
        }
    }
}

/// What decides whether the island takes a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conditions {
    pub enabled: bool,
    /// The island is on the screen (not hidden under a full-screen program).
    pub shown: bool,
    pub has_device: bool,
    /// Ctrl, Alt, Shift or a Windows key is down: the key is somebody else's.
    pub other_modifiers: bool,
}

impl Conditions {
    fn all(&self) -> bool {
        self.enabled && self.shown && self.has_device && !self.other_modifiers
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    /// Taken (no other program sees it). `Some`: a press to act on (a held key repeats); `None`: the release of a press we took.
    Take(Option<Key>),
}

/// Which presses were taken, so that a release follows its press whatever the conditions are by then (Windows must not see half a key).
#[derive(Default)]
pub struct Gate {
    taken: [Option<bool>; 3],
}

impl Gate {
    fn at_start(held: [bool; 3]) -> Gate {
        Gate { taken: held.map(|down| down.then_some(false)) }
    }

    pub fn new() -> Gate {
        Gate::default()
    }

    pub fn on_key(&mut self, vk: u32, down: bool, c: Conditions) -> Verdict {
        let Some(key) = Key::from_vk(vk) else { return Verdict::Pass };
        let i = key as usize;
        if down {
            // A repeat is still part of the original press, even after a settings change.
            if !*self.taken[i].get_or_insert(c.all()) {
                return Verdict::Pass;
            }
            Verdict::Take(c.all().then_some(key))
        } else if self.taken[i].take() == Some(true) {
            Verdict::Take(None)
        } else {
            Verdict::Pass
        }
    }
}

/// What the island tells the hook thread (read there without a lock).
#[derive(Default)]
pub struct Shared {
    pub enabled: AtomicBool,
    pub held: AtomicBool,
    pub shown: AtomicBool,
    pub has_device: AtomicBool,
}

/// Does what a key asks of the sound: steps by Windows' own rules (`plan_volume`) and remembers the last ask for a held key.
#[derive(Default)]
pub struct VolumeControl {
    pending: Option<(Instant, f32)>,
}

impl VolumeControl {
    /// The level after the change, `None` when there is no sound device.
    pub fn apply(&mut self, key: Key, now: Instant, out: &mut dyn Outputs) -> Option<Level> {
        let level = out.level()?;
        let action = match key {
            Key::Up => VolumeAction::Up,
            Key::Down => VolumeAction::Down,
            Key::Mute => VolumeAction::ToggleMute,
        };
        let pending = self.pending.filter(|(t, _)| now.saturating_duration_since(*t) < Duration::from_millis(PENDING_MS)).map(|(_, v)| v);
        let plan = plan_volume(action, level, pending);
        if let Some(v) = plan.volume {
            out.set_volume(v);
            self.pending = Some((now, v));
        }
        if let Some(m) = plan.muted {
            out.set_muted(m);
        }
        Some(Level { volume: plan.volume.unwrap_or(level.volume), muted: plan.muted.unwrap_or(level.muted), steps: level.steps })
    }
}

struct HookState {
    gate: Gate,
    shared: Arc<Shared>,
    tx: Sender<Key>,
}

thread_local! {
    static STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
}

fn modifiers_down() -> bool {
    [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(i32::from(k.0)) } < 0)
}

unsafe extern "system" fn keyboard_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && lp.0 != 0 {
        // SAFETY: a low-level keyboard hook is given a KBDLLHOOKSTRUCT
        let kb = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let msg = wp.0 as u32;
        let down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
        if Key::from_vk(kb.vkCode).is_some() && (down || matches!(msg, WM_KEYUP | WM_SYSKEYUP)) {
            // (injected presses count too: a keyboard maker's software sends the volume keys this way)
            let taken = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let st = s.as_mut()?;
                let c = Conditions {
                    enabled: st.shared.enabled.load(Ordering::Relaxed),
                    shown: st.shared.shown.load(Ordering::Relaxed),
                    has_device: st.shared.has_device.load(Ordering::Relaxed),
                    other_modifiers: modifiers_down(),
                };
                let verdict = st.gate.on_key(kb.vkCode, down, c);
                st.shared.held.store(st.gate.taken.contains(&Some(true)), Ordering::Release);
                match verdict {
                    Verdict::Pass => None,
                    Verdict::Take(key) => {
                        if let Some(k) = key {
                            let _ = st.tx.send(k);
                        }
                        Some(())
                    }
                }
            });
            if taken.is_some() {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// The running hook; dropping it removes the hook and ends its thread (the keys go back to Windows).
pub struct Hook {
    thread: Arc<AtomicU32>,
}

impl Drop for Hook {
    fn drop(&mut self) {
        let id = self.thread.swap(u32::MAX, Ordering::AcqRel);
        if id != 0 {
            unsafe { let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)); }
        }
    }
}

/// Starts the hook. `on_key` is called on a thread of its own, never inside the hook (a slow hook would hold up every key of the PC).
/// While it is up `hyperwatch` keeps off raw keyboard input (see its docs). `None` when the worker cannot start.
pub fn start(shared: Arc<Shared>, on_key: impl Fn(Key) + Send + 'static) -> Option<Hook> {
    let (tx, rx) = channel::<Key>();
    std::thread::Builder::new()
        .name("volkeys-dispatch".into())
        .spawn(move || {
            for k in rx {
                on_key(k);
            }
        })
        .ok()?;
    let thread_id = Arc::new(AtomicU32::new(0));
    let ready = thread_id.clone();
    std::thread::Builder::new()
        .name("volkeys-hook".into())
        .spawn(move || {
            let thread = unsafe { GetCurrentThreadId() };
            let mut probe = MSG::default();
            unsafe {
                let _ = PeekMessageW(&mut probe, None, 0, 0, PM_NOREMOVE);
            }
            // Publish only once the message queue exists. A drop during startup cancels installation.
            if ready.compare_exchange(0, thread, Ordering::AcqRel, Ordering::Acquire).is_err() {
                return;
            }
            let held = [0xAF, 0xAE, 0xAD].map(|vk| unsafe { GetAsyncKeyState(vk) } < 0);
            STATE.with(|s| *s.borrow_mut() = Some(HookState { gate: Gate::at_start(held), shared, tx }));
            let _up = crate::sysstatus::hyperwatch::HookUp::new();
            let hook: Option<HHOOK> = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0) }.ok();
            if hook.is_none() {
                ready.store(0, Ordering::Release);
                log::warn!("islet: could not install the volume key hook");
                return;
            }
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if let Some(h) = hook {
                unsafe {
                    let _ = UnhookWindowsHookEx(h);
                }
            }
            STATE.with(|s| *s.borrow_mut() = None);
        })
        .ok()?;
    Some(Hook { thread: thread_id })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shellhost::appcmd::{Level, MediaAction, Outputs};
    use std::time::{Duration, Instant};

    const UP: u32 = 0xAF;
    const DOWN: u32 = 0xAE;
    const MUTE: u32 = 0xAD;

    fn ok() -> Conditions {
        Conditions { enabled: true, shown: true, has_device: true, other_modifiers: false }
    }

    #[test]
    fn a_plain_key_is_taken_and_its_release_with_it() {
        let mut g = Gate::new();
        assert_eq!(g.on_key(UP, true, ok()), Verdict::Take(Some(Key::Up)));
        assert_eq!(g.on_key(UP, false, ok()), Verdict::Take(None));
    }

    #[test]
    fn a_held_key_repeats_are_each_an_action() {
        let mut g = Gate::new();
        for _ in 0..3 {
            assert_eq!(g.on_key(DOWN, true, ok()), Verdict::Take(Some(Key::Down)));
        }
    }

    #[test]
    fn a_key_already_down_when_the_hook_starts_is_windows() {
        let mut g = Gate::at_start([true, false, false]);
        assert_eq!(g.on_key(0xAF, true, ok()), Verdict::Pass);
        assert_eq!(g.on_key(0xAF, false, ok()), Verdict::Pass);
        assert_eq!(g.on_key(0xAF, true, ok()), Verdict::Take(Some(Key::Up)));
    }

    #[test]
    fn repeats_keep_the_first_press_until_release() {
        let mut g = Gate::new();
        let off = Conditions { enabled: false, ..ok() };
        g.on_key(UP, true, ok());
        assert_eq!(g.on_key(UP, true, off), Verdict::Take(None));
        assert_eq!(g.on_key(UP, false, off), Verdict::Take(None));
        g.on_key(UP, true, off);
        assert_eq!(g.on_key(UP, true, ok()), Verdict::Pass);
        assert_eq!(g.on_key(UP, false, ok()), Verdict::Pass);
    }

    #[test]
    fn each_condition_false_passes_the_press() {
        for c in [
            Conditions { enabled: false, ..ok() },
            Conditions { shown: false, ..ok() },
            Conditions { has_device: false, ..ok() },
            Conditions { other_modifiers: true, ..ok() },
        ] {
            assert_eq!(Gate::new().on_key(UP, true, c), Verdict::Pass, "{c:?}");
        }
    }

    #[test]
    fn a_taken_press_keeps_its_release_when_conditions_turn_false() {
        let mut g = Gate::new();
        assert_eq!(g.on_key(MUTE, true, ok()), Verdict::Take(Some(Key::Mute)));
        let gone = Conditions { shown: false, enabled: false, ..ok() };
        assert_eq!(g.on_key(MUTE, false, gone), Verdict::Take(None), "Windows must not see half a key");
    }

    #[test]
    fn a_passed_press_keeps_its_release_when_conditions_turn_true() {
        let mut g = Gate::new();
        assert_eq!(g.on_key(UP, true, Conditions { shown: false, ..ok() }), Verdict::Pass);
        assert_eq!(g.on_key(UP, false, ok()), Verdict::Pass);
    }

    #[test]
    fn other_keys_always_pass() {
        let mut g = Gate::new();
        assert_eq!(g.on_key(0xB3, true, ok()), Verdict::Pass, "play/pause is not ours");
        assert_eq!(g.on_key(0x41, true, ok()), Verdict::Pass);
        assert_eq!(Key::from_vk(0x41), None);
    }

    #[test]
    fn the_three_keys_are_tracked_apart() {
        let mut g = Gate::new();
        assert_eq!(g.on_key(UP, true, ok()), Verdict::Take(Some(Key::Up)));
        assert_eq!(g.on_key(MUTE, true, Conditions { shown: false, ..ok() }), Verdict::Pass);
        assert_eq!(g.on_key(UP, false, ok()), Verdict::Take(None), "the release of Up is still ours");
        assert_eq!(g.on_key(MUTE, false, ok()), Verdict::Pass);
    }

    struct Fake {
        level: Option<Level>,
        volumes: Vec<f32>,
        mutes: Vec<bool>,
    }

    impl Fake {
        fn at(volume: f32, muted: bool) -> Fake {
            Fake { level: Some(Level { volume, muted, steps: 0 }), volumes: Vec::new(), mutes: Vec::new() }
        }
    }

    impl Outputs for Fake {
        fn media(&mut self, _: MediaAction) {}
        fn level(&mut self) -> Option<Level> {
            self.level
        }
        fn set_volume(&mut self, fraction: f32) {
            self.volumes.push(fraction);
        }
        fn set_muted(&mut self, muted: bool) {
            self.mutes.push(muted);
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn up_steps_two_percent() {
        let (mut c, mut f) = (VolumeControl::default(), Fake::at(0.50, false));
        let l = c.apply(Key::Up, Instant::now(), &mut f).expect("a level");
        assert!(near(l.volume, 0.52) && !l.muted, "{l:?}");
        assert!(f.volumes.len() == 1 && near(f.volumes[0], 0.52));
    }

    #[test]
    fn up_on_a_muted_device_unmutes() {
        let (mut c, mut f) = (VolumeControl::default(), Fake::at(0.30, true));
        let l = c.apply(Key::Up, Instant::now(), &mut f).unwrap();
        assert!(!l.muted);
        assert_eq!(f.mutes, [false]);
    }

    #[test]
    fn mute_toggles_and_leaves_the_volume() {
        let (mut c, mut f) = (VolumeControl::default(), Fake::at(0.50, false));
        let l = c.apply(Key::Mute, Instant::now(), &mut f).unwrap();
        assert!(l.muted && near(l.volume, 0.50));
        assert_eq!(f.mutes, [true]);
        assert!(f.volumes.is_empty());
    }

    #[test]
    fn two_quick_presses_do_not_lose_a_step() {
        let (mut c, mut f) = (VolumeControl::default(), Fake::at(0.50, false));
        let t = Instant::now();
        c.apply(Key::Up, t, &mut f).unwrap();
        // the endpoint has not reported the first change yet: it still reads 0.50
        let l = c.apply(Key::Up, t + Duration::from_millis(100), &mut f).unwrap();
        assert!(near(l.volume, 0.54), "{l:?}");
    }

    #[test]
    fn down_stops_at_zero() {
        let (mut c, mut f) = (VolumeControl::default(), Fake::at(0.01, false));
        assert!(near(c.apply(Key::Down, Instant::now(), &mut f).unwrap().volume, 0.0));
        let (mut c, mut f) = (VolumeControl::default(), Fake::at(0.0, false));
        assert!(near(c.apply(Key::Down, Instant::now(), &mut f).unwrap().volume, 0.0));
    }

    #[test]
    fn no_level_means_no_change() {
        let (mut c, mut f) = (VolumeControl::default(), Fake { level: None, volumes: Vec::new(), mutes: Vec::new() });
        assert!(c.apply(Key::Up, Instant::now(), &mut f).is_none());
        assert!(f.volumes.is_empty() && f.mutes.is_empty());
    }
}
