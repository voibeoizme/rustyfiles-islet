//! Islet's quick paste (rustyfiles' island): hold the middle mouse button anywhere, or Ctrl + the left one over a text cursor
//! (`I-beam`), half a second over another program's window, and the island lists the pinned and recent texts to paste there. A low-level mouse hook on a thread of its own follows the
//! press ([`Gesture`], pure and tested): the press is held back while it may become the gesture and given back to the program
//! (`SendInput`) when it does not (the button let go early, or the pointer moved); a press that became the gesture never reaches the
//! program. Windows of this process and, from a program that is not elevated, those of elevated programs are left alone (Windows
//! would not let the paste through there).

use std::cell::RefCell;
use std::sync::mpsc::channel;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput, VIRTUAL_KEY,
    VK_CONTROL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSORINFO, CallNextHookEx, DispatchMessageW, GetCursorInfo, GetMessageW, GetSystemMetrics, GetWindowThreadProcessId, HHOOK, IDC_IBEAM, KillTimer, LoadCursorW, MSG,
    MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SetTimer,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_MOUSE_LL, WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_QUIT,
    WM_TIMER, WindowFromPoint,
};

/// How long the press is held (Islet: half a second for both).
pub const HOLD_MS: u32 = 500;
/// How far the pointer may move during the hold (px).
pub const SLACK: i32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
}

/// What to give back to the program after a press was held back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replay {
    None,
    /// The button went down (the pointer moved: a drag goes on).
    Down,
    /// Down and up (let go before the time: a plain click).
    Click,
}

/// What the hook should do with the hold timer on this step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timer {
    Keep,
    Start(u64),
    Cancel,
}

/// One step of the gesture: whether the hook swallows the event, what to give back, and how to update the hold timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub swallow: bool,
    pub replay: Replay,
    pub timer: Timer,
}

impl Step {
    const PASS: Step = Step { swallow: false, replay: Replay::None, timer: Timer::Keep };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum State {
    #[default]
    Idle,
    Holding,
    Fired,
}

/// The long press (Islet's `LongPressGesture`), pure.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gesture {
    state: State,
    button: Option<Button>,
    hold_id: u64,
    x: i32,
    y: i32,
}

impl Gesture {
    /// A press that may start it: the middle button anywhere, or Ctrl + left over a text cursor.
    pub fn is_candidate(button: Button, ctrl: bool, text_cursor: bool) -> bool {
        button == Button::Middle || (ctrl && text_cursor)
    }

    pub fn button(&self) -> Option<Button> {
        self.button
    }

    pub fn down(&mut self, button: Button, eligible: bool, x: i32, y: i32) -> Step {
        if self.state == State::Holding {
            // another button while holding: the held press goes back and this one passes
            self.state = State::Idle;
            return Step { swallow: false, replay: Replay::Down, timer: Timer::Cancel };
        }
        if self.state == State::Fired || !eligible {
            return Step::PASS;
        }
        self.hold_id = self.hold_id.wrapping_add(1);
        self.state = State::Holding;
        self.button = Some(button);
        self.x = x;
        self.y = y;
        Step { swallow: true, replay: Replay::None, timer: Timer::Start(self.hold_id) }
    }

    pub fn moved(&mut self, x: i32, y: i32) -> Step {
        if self.state == State::Holding && ((x - self.x).abs() > SLACK || (y - self.y).abs() > SLACK) {
            self.state = State::Idle;
            return Step { swallow: false, replay: Replay::Down, timer: Timer::Cancel };
        }
        Step::PASS
    }

    pub fn up(&mut self, button: Button) -> Step {
        if Some(button) != self.button || self.state == State::Idle {
            return Step::PASS;
        }
        let replay = if self.state == State::Holding { Replay::Click } else { Replay::None };
        self.state = State::Idle;
        Step { swallow: true, replay, timer: Timer::Cancel }
    }

    /// The hold's time is up: it fires when the press is still held for the matching `hold_id`.
    pub fn elapsed(&mut self, hold_id: u64) -> bool {
        if self.state != State::Holding || hold_id != self.hold_id {
            return false;
        }
        self.state = State::Fired;
        true
    }
}

/// What the hook tells.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// The gesture: where the press was (device px) and whether the pointer was a text cursor (an I-beam: a place to paste).
    Fired { x: i32, y: i32, text_cursor: bool },
    /// A button went down somewhere (device px): an open list closes when it is outside.
    Pressed { x: i32, y: i32 },
}

const MSG_REPLAY: u32 = WM_APP + 7;

struct HookState {
    gesture: Gesture,
    tx: std::sync::mpsc::Sender<Event>,
    thread: u32,
    timer: Option<(usize, u64)>,
    elevated: bool,
}

impl HookState {
    fn cancel_timer(&mut self) {
        if let Some((id, _)) = self.timer.take() {
            unsafe {
                let _ = KillTimer(None, id);
            }
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        // (LLMHF_INJECTED: our own replays, and other programs' input, pass)
        if info.flags & 1 == 0 {
            let swallow = STATE.with(|s| s.borrow_mut().as_mut().is_some_and(|st| handle(st, wparam.0 as u32, info)));
            if swallow {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn handle(st: &mut HookState, msg: u32, info: &MSLLHOOKSTRUCT) -> bool {
    let (x, y) = (info.pt.x, info.pt.y);
    let step = match msg {
        WM_LBUTTONDOWN | WM_MBUTTONDOWN => {
            let button = if msg == WM_MBUTTONDOWN { Button::Middle } else { Button::Left };
            let _ = st.tx.send(Event::Pressed { x, y });
            let candidate = match button {
                Button::Middle => true,
                Button::Left => {
                    let ctrl = unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) } as u16 & 0x8000 != 0;
                    Gesture::is_candidate(button, ctrl, ctrl && is_text_cursor())
                }
            };
            let eligible = candidate && eligible_at(x, y, st.elevated);
            st.gesture.down(button, eligible, x, y)
        }
        WM_LBUTTONUP => st.gesture.up(Button::Left),
        WM_MBUTTONUP => st.gesture.up(Button::Middle),
        WM_MOUSEMOVE => st.gesture.moved(x, y),
        _ => return false,
    };
    match step.timer {
        Timer::Keep => {}
        Timer::Cancel => st.cancel_timer(),
        Timer::Start(hold_id) => {
            st.cancel_timer();
            let id = unsafe { SetTimer(None, 0, HOLD_MS, None) };
            if id != 0 {
                st.timer = Some((id, hold_id));
            }
        }
    }
    if step.replay != Replay::None {
        // (sent from the thread's loop, after the hook has returned: input sent from inside a hook is not seen in order)
        let middle = st.gesture.button() == Some(Button::Middle);
        let click = step.replay == Replay::Click;
        unsafe {
            let _ = PostThreadMessageW(st.thread, MSG_REPLAY, WPARAM(middle as usize), LPARAM(click as isize));
        }
    }
    step.swallow
}

/// Whether the window under the point is another program's (and one a paste can reach).
fn eligible_at(x: i32, y: i32, self_elevated: bool) -> bool {
    unsafe {
        let h = WindowFromPoint(POINT { x, y });
        if h.is_invalid() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return false;
        }
        self_elevated || !process_elevated(pid)
    }
}

/// Whether a process runs elevated (one that cannot be looked at counts as elevated).
fn process_elevated(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let r = token_elevated(p);
        let _ = CloseHandle(p);
        r.unwrap_or(true)
    }
}

fn token_elevated(process: HANDLE) -> Option<bool> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let mut e = TOKEN_ELEVATION::default();
        let mut got = 0u32;
        let ok = GetTokenInformation(token, TokenElevation, Some(&mut e as *mut _ as *mut _), size_of::<TOKEN_ELEVATION>() as u32, &mut got).is_ok();
        let _ = CloseHandle(token);
        ok.then_some(e.TokenIsElevated != 0)
    }
}

fn self_elevated() -> bool {
    unsafe { token_elevated(windows::Win32::System::Threading::GetCurrentProcess()).unwrap_or(false) }
}

/// The running hook; dropping it removes the hook and ends its thread.
pub struct Hook {
    thread: u32,
}

impl Drop for Hook {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

/// Starts the hook. `on_event` is called on a thread of its own (the hook never waits for it).
pub fn start(on_event: impl Fn(Event) + Send + 'static) -> Option<Hook> {
    let (tx, rx) = channel::<Event>();
    std::thread::Builder::new()
        .name("quickpaste-dispatch".into())
        .spawn(move || {
            for e in rx {
                on_event(e);
            }
        })
        .ok()?;
    let (ready_tx, ready_rx) = channel::<Option<u32>>();
    std::thread::Builder::new()
        .name("quickpaste-hook".into())
        .spawn(move || {
            let thread = unsafe { GetCurrentThreadId() };
            let mut probe = MSG::default();
            unsafe {
                let _ = PeekMessageW(&mut probe, None, 0, 0, PM_NOREMOVE);
            }
            STATE.with(|s| *s.borrow_mut() = Some(HookState { gesture: Gesture::default(), tx, thread, timer: None, elevated: self_elevated() }));
            let hook: Option<HHOOK> = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) }.ok();
            let _ = ready_tx.send(hook.map(|_| thread));
            if hook.is_none() {
                return;
            }
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
                if msg.message == WM_TIMER && msg.hwnd.is_invalid() {
                    let fired_id = msg.wParam.0;
                    // Win32 thread timers are periodic: always kill the timer that fired so no orphaned timer can linger.
                    unsafe {
                        let _ = KillTimer(None, fired_id);
                    }
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            if let Some((active_id, hold_id)) = st.timer {
                                if active_id == fired_id {
                                    st.timer = None;
                                    if st.gesture.elapsed(hold_id) {
                                        let mut p = POINT::default();
                                        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
                                        let _ = st.tx.send(Event::Fired { x: p.x, y: p.y, text_cursor: is_text_cursor() });
                                    }
                                }
                            }
                        }
                    });
                    continue;
                }
                if msg.message == MSG_REPLAY {
                    press(msg.wParam.0 != 0, msg.lParam.0 != 0);
                    continue;
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            unsafe {
                if let Some(h) = hook {
                    let _ = UnhookWindowsHookEx(h);
                }
            }
            STATE.with(|s| {
                if let Some(mut st) = s.borrow_mut().take() {
                    st.cancel_timer();
                }
            });
        })
        .ok()?;
    let thread = ready_rx.recv_timeout(Duration::from_secs(3)).ok().flatten()?;
    Some(Hook { thread })
}

/// Whether the pointer is the text cursor (an I-beam) right now.
pub fn is_text_cursor() -> bool {
    unsafe {
        let mut ci = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut ci).is_err() || ci.flags.0 & 1 == 0 {
            return false;
        }
        LoadCursorW(None, IDC_IBEAM).is_ok_and(|ib| ib.0 == ci.hCursor.0)
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, size_of::<INPUT>() as i32);
    }
}

/// Gives a held-back press to the program: the button down, or a whole click.
fn press(middle: bool, click: bool) {
    let (down, up) = if middle { (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) };
    if click { send(&[mouse(down, 0, 0), mouse(up, 0, 0)]) } else { send(&[mouse(down, 0, 0)]) }
}

fn move_to(x: i32, y: i32) -> INPUT {
    let (vx, vy) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)) };
    let (vw, vh) = unsafe { (GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2), GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2)) };
    let dx = ((x - vx) as f64 * 65535.0 / (vw - 1) as f64).round() as i32;
    let dy = ((y - vy) as f64 * 65535.0 / (vh - 1) as f64).round() as i32;
    mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, dx, dy)
}

/// A left click at `at` (device px), the pointer then back at `back`: puts the caret where the gesture was.
pub fn click_at(at: (i32, i32), back: (i32, i32)) {
    send(&[move_to(at.0, at.1), mouse(MOUSEEVENTF_LEFTDOWN, 0, 0), mouse(MOUSEEVENTF_LEFTUP, 0, 0), move_to(back.0, back.1)]);
}

/// Ctrl+V.
pub fn ctrl_v() {
    let v = VIRTUAL_KEY(0x56);
    send(&[key(VK_CONTROL, KEYBD_EVENT_FLAGS(0)), key(v, KEYBD_EVENT_FLAGS(0)), key(v, KEYEVENTF_KEYUP), key(VK_CONTROL, KEYEVENTF_KEYUP)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_middle_press_fires_and_never_reaches_the_program() {
        let mut g = Gesture::default();
        let step = g.down(Button::Middle, true, 100, 100);
        let Timer::Start(t1) = step.timer else { panic!("expected Timer::Start") };
        assert_eq!(step, Step { swallow: true, replay: Replay::None, timer: Timer::Start(t1) });
        assert_eq!(g.moved(103, 98), Step::PASS);
        assert!(g.elapsed(t1));
        assert_eq!(g.up(Button::Middle), Step { swallow: true, replay: Replay::None, timer: Timer::Cancel });
    }

    #[test]
    fn a_short_press_is_given_back_as_a_click_and_a_drag_as_a_press() {
        let mut g = Gesture::default();
        let Timer::Start(t1) = g.down(Button::Middle, true, 0, 0).timer else { panic!("expected Timer::Start") };
        assert_eq!(g.up(Button::Middle), Step { swallow: true, replay: Replay::Click, timer: Timer::Cancel });
        assert!(!g.elapsed(t1));
        let Timer::Start(t2) = g.down(Button::Left, true, 0, 0).timer else { panic!("expected Timer::Start") };
        assert_eq!(g.moved(20, 0), Step { swallow: false, replay: Replay::Down, timer: Timer::Cancel });
        assert!(!g.elapsed(t2));
        assert_eq!(g.up(Button::Left), Step::PASS);
    }

    #[test]
    fn only_candidates_on_other_windows_start_it() {
        assert!(Gesture::is_candidate(Button::Middle, false, false));
        assert!(Gesture::is_candidate(Button::Left, true, true));
        assert!(!Gesture::is_candidate(Button::Left, false, true));
        let mut g = Gesture::default();
        assert_eq!(g.down(Button::Middle, false, 0, 0), Step::PASS);
        assert!(!g.elapsed(1));
    }

    #[test]
    fn ctrl_left_requires_text_cursor_while_middle_works_anywhere() {
        assert!(!Gesture::is_candidate(Button::Left, true, false));
        assert!(Gesture::is_candidate(Button::Left, true, true));
        assert!(!Gesture::is_candidate(Button::Left, false, true));
        assert!(Gesture::is_candidate(Button::Middle, false, false));
    }

    #[test]
    fn rapid_clicks_cancel_timer_and_ignore_stale_timer() {
        let mut g = Gesture::default();
        let Timer::Start(t1) = g.down(Button::Left, true, 10, 10).timer else { panic!("expected Timer::Start") };
        assert_eq!(g.up(Button::Left), Step { swallow: true, replay: Replay::Click, timer: Timer::Cancel });
        let Timer::Start(t2) = g.down(Button::Left, true, 10, 10).timer else { panic!("expected Timer::Start") };
        assert_ne!(t1, t2);
        assert!(!g.elapsed(t1));
        assert_eq!(g.up(Button::Left), Step { swallow: true, replay: Replay::Click, timer: Timer::Cancel });

        let Timer::Start(t3) = g.down(Button::Left, true, 10, 10).timer else { panic!("expected Timer::Start") };
        assert!(!g.elapsed(t1));
        assert!(!g.elapsed(t2));
        assert!(g.elapsed(t3));
        assert_eq!(g.up(Button::Left), Step { swallow: true, replay: Replay::None, timer: Timer::Cancel });
    }

    #[test]
    fn drag_and_second_button_cancel_timer() {
        let mut g = Gesture::default();
        let Timer::Start(t1) = g.down(Button::Left, true, 50, 50).timer else { panic!("expected Timer::Start") };
        assert_eq!(g.moved(50 + SLACK + 1, 50), Step { swallow: false, replay: Replay::Down, timer: Timer::Cancel });
        assert!(!g.elapsed(t1));

        let Timer::Start(t2) = g.down(Button::Middle, true, 50, 50).timer else { panic!("expected Timer::Start") };
        assert_eq!(g.down(Button::Left, false, 50, 50), Step { swallow: false, replay: Replay::Down, timer: Timer::Cancel });
        assert!(!g.elapsed(t2));
    }
}
