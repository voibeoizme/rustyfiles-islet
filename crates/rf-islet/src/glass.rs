//! Self-contained glass backdrop & tone/palette logic for Islet (`IslandGlass`, `Palette`, `Tint`), talking directly to
//! `rf_win::glass` and `rf_win::dock::layout` without depending on `rf-app`.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use gpui_kit::{Hsla, rgb};
use rf_win::dock::layout::radius;
use rf_win::glass::{GlassOptions, GlassState, Shadow};

/// Millisecond clock shared across the island's animations and glass easing.
pub fn now_ms() -> u64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_millis() as u64
}

pub fn glass_available() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var_os("RUSTYFILES_NO_BACKDROP").is_none())
}

static PLAIN: AtomicBool = AtomicBool::new(false);

pub fn plain() -> bool {
    PLAIN.load(Ordering::Relaxed)
}

pub fn set_plain(on: bool) {
    PLAIN.store(on, Ordering::Relaxed);
}

static OLED: AtomicBool = AtomicBool::new(false);

pub fn set_theme(theme: crate::settings::SurfaceTheme, plain: bool) {
    use crate::settings::SurfaceTheme;
    OLED.store(theme == SurfaceTheme::Black, Ordering::Relaxed);
    set_adaptive(theme == SurfaceTheme::Auto);
    set_plain(plain || theme == SurfaceTheme::Black);
}

static ADAPTIVE: AtomicBool = AtomicBool::new(true);

pub fn set_adaptive(on: bool) {
    ADAPTIVE.store(on, Ordering::Relaxed);
}

fn adaptive() -> bool {
    ADAPTIVE.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub rgb: u32,
    pub alpha: f32,
}

impl Tint {
    pub const fn new(rgb: u32, alpha: f32) -> Tint {
        Tint { rgb, alpha }
    }

    pub fn hsla(self) -> Hsla {
        let mut h: Hsla = rgb(self.rgb).into();
        h.a = self.alpha;
        h
    }

    pub fn mix(a: Tint, b: Tint, t: f32) -> Tint {
        let t = t.clamp(0.0, 1.0);
        let ch = |shift: u32| {
            let (x, y) = (((a.rgb >> shift) & 0xFF) as f32, ((b.rgb >> shift) & 0xFF) as f32);
            (x + (y - x) * t).round() as u32
        };
        Tint { rgb: ch(16) << 16 | ch(8) << 8 | ch(0), alpha: a.alpha + (b.alpha - a.alpha) * t }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub mix: f32,
}

impl Palette {
    pub fn of(dark: bool) -> Palette {
        Palette { mix: if dark { 0.0 } else { 1.0 } }
    }

    fn pick(self, f: impl Fn(bool) -> Tint) -> Tint {
        Tint::mix(f(true), f(false), self.mix)
    }

    pub fn fallback_fill(self) -> Tint {
        self.pick(fallback_fill)
    }

    pub fn text(self) -> Tint {
        self.pick(text)
    }

    pub fn text_secondary(self) -> Tint {
        self.pick(text_secondary)
    }

    pub fn field_fill(self) -> Tint {
        self.pick(field_fill)
    }

    pub fn hover_fill(self) -> Tint {
        self.pick(hover_fill)
    }

    pub fn pressed_fill(self) -> Tint {
        self.pick(pressed_fill)
    }

    pub fn press_plate(self) -> Tint {
        self.pick(press_plate)
    }

    pub fn separator(self) -> Tint {
        self.pick(separator)
    }

    pub fn placeholder_fill(self) -> Tint {
        self.pick(placeholder_fill)
    }
}

pub fn fallback_fill(dark: bool) -> Tint {
    if OLED.load(Ordering::Relaxed) {
        return Tint::new(0, 1.0);
    }
    let solid = !glass_available() || plain();
    if dark { Tint::new(0x1C1C1E, if solid { 1.0 } else { 0.72 }) } else { Tint::new(0xF5F5F7, if solid { 1.0 } else { 0.78 }) }
}

pub fn text(dark: bool) -> Tint {
    if dark { Tint::new(0xFFFFFF, 0.94) } else { Tint::new(0x1A1A1A, 0.92) }
}

pub fn text_secondary(dark: bool) -> Tint {
    if dark { Tint::new(0xFFFFFF, 0.70) } else { Tint::new(0x000000, 0.62) }
}

pub fn field_fill(dark: bool) -> Tint {
    if dark { Tint::new(0xFFFFFF, 0.10) } else { Tint::new(0x000000, 0.07) }
}

pub fn hover_fill(dark: bool) -> Tint {
    if dark { Tint::new(0xFFFFFF, 0.10) } else { Tint::new(0x000000, 0.08) }
}

pub fn pressed_fill(dark: bool) -> Tint {
    if dark { Tint::new(0xFFFFFF, 0.16) } else { Tint::new(0x000000, 0.13) }
}

pub fn press_plate(dark: bool) -> Tint {
    if dark { Tint::new(0xFFFFFF, 0.24) } else { Tint::new(0x000000, 0.19) }
}

pub fn separator(dark: bool) -> Tint {
    if dark { Tint::new(0xFFFFFF, 0.22) } else { Tint::new(0x000000, 0.20) }
}

pub fn placeholder_fill(dark: bool) -> Tint {
    if dark { Tint::new(0xFFFFFF, 0.14) } else { Tint::new(0x000000, 0.10) }
}

pub const TO_DARK_TEXT_ABOVE: f32 = 0.58;
pub const TO_LIGHT_TEXT_BELOW: f32 = 0.46;
pub const EASE_MS: u64 = 300;

/// A black desktop has zero luminance. Allow for small spill from nearby pixels
/// in the glass pyramid before treating a bright capture as suspect.
pub(crate) fn suspect_on_black(luma: Option<f32>) -> bool {
    luma.is_some_and(|v| v.is_finite() && v > 0.08)
}

pub fn wants_light_glass(now_light: bool, luma: f32) -> bool {
    if now_light { luma >= TO_LIGHT_TEXT_BELOW } else { luma > TO_DARK_TEXT_ABOVE }
}

pub fn ease(elapsed_ms: u64) -> f32 {
    let t = (elapsed_ms as f32 / EASE_MS as f32).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    system_dark: bool,
    light: bool,
    from: f32,
    to: f32,
    since_ms: u64,
}

impl Tone {
    pub fn new(system_dark: bool) -> Tone {
        let to = if system_dark { 0.0 } else { 1.0 };
        Tone { system_dark, light: !system_dark, from: to, to, since_ms: 0 }
    }

    pub fn glass_dark(&self) -> bool {
        !self.light
    }

    pub fn mix(&self, now_ms: u64) -> f32 {
        if self.from == self.to {
            return self.to;
        }
        self.from + (self.to - self.from) * ease(now_ms.saturating_sub(self.since_ms))
    }

    pub fn settled(&self, now_ms: u64) -> bool {
        self.from == self.to || now_ms.saturating_sub(self.since_ms) >= EASE_MS
    }

    fn retarget(&mut self, light: bool, now_ms: u64) {
        if light == self.light {
            return;
        }
        self.from = self.mix(now_ms);
        self.to = if light { 1.0 } else { 0.0 };
        self.since_ms = now_ms;
        self.light = light;
    }

    pub fn set_system(&mut self, dark: bool, backdrop_known: bool, now_ms: u64) -> bool {
        self.system_dark = dark;
        if backdrop_known {
            return false;
        }
        let before = self.light;
        self.retarget(!dark, now_ms);
        before != self.light
    }

    pub fn feed(&mut self, luma: Option<f32>, now_ms: u64) -> bool {
        let before = self.light;
        let want = match luma {
            Some(l) if l.is_finite() => wants_light_glass(self.light, l),
            _ => !self.system_dark,
        };
        self.retarget(want, now_ms);
        before != self.light
    }
}

pub const RETRY_AFTER_MS: [u64; 3] = [5_000, 30_000, 120_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Running,
    Failed { at_ms: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Nothing,
    GiveUp(String),
    Retry,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub phase: Phase,
    pub retries: usize,
}

impl Default for Machine {
    fn default() -> Self {
        Machine { phase: Phase::Starting, retries: 0 }
    }
}

impl Machine {
    pub fn fallback(&self) -> bool {
        self.phase != Phase::Running
    }

    pub fn settled(&self) -> bool {
        matches!(self.phase, Phase::Running)
    }

    pub fn attach_failed(&mut self, now_ms: u64) {
        self.phase = Phase::Failed { at_ms: now_ms };
    }

    pub fn observe(&mut self, engine: &GlassState, now_ms: u64) -> Act {
        match self.phase {
            Phase::Failed { at_ms } => match RETRY_AFTER_MS.get(self.retries) {
                Some(&wait) if now_ms.saturating_sub(at_ms) >= wait => {
                    self.retries += 1;
                    self.phase = Phase::Starting;
                    Act::Retry
                }
                _ => Act::Nothing,
            },
            Phase::Starting | Phase::Running => match engine {
                GlassState::Running => {
                    self.phase = Phase::Running;
                    Act::Nothing
                }
                GlassState::Starting => Act::Nothing,
                GlassState::Failed(why) => {
                    self.phase = Phase::Failed { at_ms: now_ms };
                    Act::GiveUp(why.clone())
                }
                GlassState::Off => {
                    self.phase = Phase::Failed { at_ms: now_ms };
                    Act::GiveUp("the engine no longer holds this window".into())
                }
            },
        }
    }
}

pub fn radius_px(scale: f32) -> f32 {
    radius() * scale.max(0.1)
}

pub fn options(dark: bool, scale: f32, shape: [f32; 4]) -> GlassOptions {
    GlassOptions {
        dark,
        radius_px: Some(radius_px(scale)),
        cut_corners: true,
        shape: Some(shape),
        shadow: rf_win::dock::layout::shadow_on().then_some(Shadow::SOFT),
    }
}

pub const NO_SHAPE: [f32; 4] = [0.0; 4];

pub struct IslandGlass {
    hwnd: isize,
    machine: Machine,
    tone: Tone,
    scale: f32,
    shape: [f32; 4],
    sent_dark: bool,
    sent_radius: f32,
    attached: bool,
    hidden: bool,
    plain: bool,
    radius: Option<f32>,
}

impl IslandGlass {
    pub fn new() -> IslandGlass {
        IslandGlass {
            hwnd: 0,
            machine: Machine::default(),
            tone: Tone::new(true),
            scale: 1.0,
            shape: NO_SHAPE,
            sent_dark: true,
            sent_radius: rf_win::dock::layout::DEFAULT_RADIUS,
            attached: false,
            hidden: false,
            plain: plain(),
            radius: None,
        }
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        if hidden == self.hidden {
            return;
        }
        self.hidden = hidden;
        if self.attached {
            rf_win::glass::set_options(self.hwnd, self.engine_options());
        }
    }

    pub fn set_plain(&mut self, plain: bool) {
        if plain == self.plain {
            return;
        }
        self.plain = plain;
        if self.attached {
            rf_win::glass::set_options(self.hwnd, self.engine_options());
        }
    }

    pub fn plain(&self) -> bool {
        self.plain
    }

    pub fn hwnd(&self) -> isize {
        self.hwnd
    }

    fn engine_options(&self) -> GlassOptions {
        let mut o = options(self.sent_dark, self.scale, if self.hidden || self.plain { NO_SHAPE } else { self.shape });
        if let Some(r) = self.radius {
            o.radius_px = Some(r * self.scale.max(0.1));
        }
        o
    }

    pub fn set_frame(&mut self, shape: [f32; 4], radius: f32) {
        if shape == self.shape && self.radius == Some(radius) {
            return;
        }
        self.shape = shape;
        self.radius = Some(radius);
        if self.attached && !self.hidden && !self.plain {
            rf_win::glass::set_options(self.hwnd, self.engine_options());
        }
    }

    pub fn set_shape(&mut self, shape: [f32; 4]) {
        if shape == self.shape {
            return;
        }
        self.shape = shape;
        if self.attached && !self.hidden && !self.plain {
            rf_win::glass::set_options(self.hwnd, self.engine_options());
        }
    }

    pub fn shape(&self) -> [f32; 4] {
        self.shape
    }

    pub fn fallback(&self) -> bool {
        self.machine.fallback()
    }

    pub fn settled(&self) -> bool {
        self.machine.settled()
    }

    pub fn palette(&self, now_ms: u64) -> Palette {
        Palette { mix: self.tone.mix(now_ms) }
    }

    pub fn dark(&self) -> bool {
        self.tone.glass_dark()
    }

    pub fn tone_settled(&self, now_ms: u64) -> bool {
        self.tone.settled(now_ms)
    }

    pub fn poll_tone(&mut self, now_ms: u64) -> bool {
        if !adaptive() {
            let changed = self.tone.feed(None, now_ms);
            if changed {
                self.send_tint();
            }
            return changed;
        }
        if self.hidden {
            return false;
        }
        let luma = if self.attached && !self.machine.fallback() { rf_win::glass::backdrop_luma(self.hwnd) } else { None };
        let changed = self.tone.feed(luma, now_ms);
        if changed {
            self.send_tint();
        }
        changed
    }

    fn send_tint(&mut self) {
        let dark = self.tone.glass_dark();
        if self.attached && dark != self.sent_dark {
            rf_win::glass::set_dark(self.hwnd, dark);
            self.sent_dark = dark;
        }
    }

    pub fn start(&mut self, hwnd: isize, dark: bool, scale: f32, now_ms: u64) {
        self.hwnd = hwnd;
        self.tone = Tone::new(dark);
        self.scale = scale;
        self.machine = Machine::default();
        self.attach(now_ms);
    }

    fn attach(&mut self, now_ms: u64) {
        if self.hwnd == 0 || !glass_available() {
            self.machine.attach_failed(now_ms);
            return;
        }
        let dark = self.tone.glass_dark();
        let mut opts = options(dark, self.scale, if self.hidden { NO_SHAPE } else { self.shape });
        if let Some(r) = self.radius {
            opts.radius_px = Some(r * self.scale.max(0.1));
        }
        if rf_win::glass::attach_with(self.hwnd, opts) {
            self.sent_dark = dark;
            self.sent_radius = rf_win::dock::layout::radius();
            self.attached = true;
        } else {
            let why = match rf_win::glass::state(self.hwnd) {
                GlassState::Failed(why) => why,
                _ => "the glass engine did not accept the window".into(),
            };
            log::warn!("islet glass: {why}");
            self.release();
            self.machine.attach_failed(now_ms);
        }
    }

    pub fn sync(&mut self, dark: bool, scale: f32, now_ms: u64) {
        let scale_changed = (scale - self.scale).abs() > 0.001;
        self.scale = scale;
        let known = adaptive() && self.attached && !self.machine.fallback() && rf_win::glass::backdrop_luma(self.hwnd).is_some();
        self.tone.set_system(dark, known, now_ms);
        if !self.attached {
            return;
        }
        let radius_changed = (rf_win::dock::layout::radius() - self.sent_radius).abs() > 0.01;
        if scale_changed || radius_changed {
            self.sent_dark = self.tone.glass_dark();
            self.sent_radius = rf_win::dock::layout::radius();
            rf_win::glass::set_options(self.hwnd, self.engine_options());
        } else {
            self.send_tint();
        }
    }

    pub fn tick(&mut self, now_ms: u64) -> bool {
        let before = self.machine.fallback();
        let engine = if self.attached { rf_win::glass::state(self.hwnd) } else { GlassState::Off };
        let act = if self.attached || matches!(self.machine.phase, Phase::Failed { .. }) { self.machine.observe(&engine, now_ms) } else { Act::Nothing };
        match act {
            Act::Nothing => {}
            Act::GiveUp(why) => {
                log::warn!("islet glass: giving up on this island for now, it paints its own fill: {why}");
                self.release();
            }
            Act::Retry => {
                log::info!("islet glass: trying again");
                self.attach(now_ms);
            }
        }
        before != self.machine.fallback()
    }

    pub fn release(&mut self) {
        if self.attached {
            rf_win::glass::detach(self.hwnd);
            self.attached = false;
        }
    }
}

impl Default for IslandGlass {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for IslandGlass {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_desktop_only_needs_a_check_for_a_bright_capture() {
        for luma in [None, Some(f32::NAN), Some(0.), Some(0.03)] {
            assert!(!suspect_on_black(luma));
        }
        assert!(suspect_on_black(Some(0.55)));
    }

    #[test]
    fn island_glass_starts_nowhere_and_remembers_shape() {
        let mut g = IslandGlass::new();
        assert_eq!(g.engine_options().shape, Some([0.0; 4]));
        g.set_shape([12.0, 28.0, 330.0, 48.0]);
        assert_eq!(g.engine_options().shape, Some([12.0, 28.0, 330.0, 48.0]));
        assert_eq!(g.hwnd(), 0);
    }

    #[test]
    fn island_glass_fallback_follows_system_theme() {
        let mut g = IslandGlass::new();
        g.start(0, true, 1.0, 0);
        assert!(g.fallback());
        assert_eq!(g.palette(0).mix, 0.0);
        g.sync(false, 1.0, 1_000);
        assert_eq!(g.palette(1_300).mix, 1.0);
    }
}
