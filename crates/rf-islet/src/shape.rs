//! The island's shapes, pure (no window is touched here): its sizes (the pill, the music pill, the clock card, the player card and the
//! big island), the easing from one to another, the window that holds them, and where a drag along the top of the screen leaves it.
//! Lengths are logical px at 100 % unless said otherwise; `k` is Settings › Islet › Size as a factor (85 % = 0.85), `dev` the
//! monitor's device px per logical px.

use rf_win::dock::{grow, magnify, spring};

/// A shape of the island: width, height, corner radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: f32,
    pub h: f32,
    pub r: f32,
}

impl Size {
    pub const fn new(w: f32, h: f32, r: f32) -> Size {
        Size { w, h, r }
    }

    /// At Settings › Islet › Size.
    pub fn at(self, k: f32) -> Size {
        Size { w: self.w * k, h: self.h * k, r: self.r * k }
    }

    fn area(self) -> f32 {
        self.w * self.h
    }
}

/// The resting pill (nothing playing): the time.
pub const PILL: Size = Size::new(200.0, 36.0, 18.0);
/// The resting pill with more than the time: the weather, a running timer or stopwatch.
pub const WIDE_PILL: Size = Size::new(260.0, 36.0, 18.0);
/// The resting pill while a quick alert (volume, brightness, battery) shows.
pub const FLASH_PILL: Size = Size::new(260.0, 36.0, 18.0);
/// A notice: the timer ran out, a battery is low.
pub const NOTICE: Size = Size::new(360.0, 64.0, 32.0);
/// A file result keeps actions below the filename and status.
pub const FILE_RESULT: Size = Size::new(400.0, 108.0, 28.0);
pub const SCREENSHOT_RESULT: Size = Size::new(460.0, 112.0, 28.0);
/// The resting pill while music plays: cover, title, bars.
pub const MUSIC_PILL: Size = Size::new(300.0, 36.0, 18.0);
/// The pill while it records (a red dot and the time), the recording's card, its setup, and a screenshot's or a video's card.
pub const REC_PILL: Size = Size::new(200.0, 36.0, 18.0);
pub const REC_CARD: Size = Size::new(380.0, 96.0, 34.0);
/// (20 px margins, the title, four rows, the buttons: their content was 230 high in a card of 214, and the buttons sat on its edge)
pub const REC_SETUP: Size = Size::new(440.0, 256.0, 34.0);
pub const SHOT: Size = Size::new(540.0, 76.0, 34.0);
/// The first click on a running timer's or stopwatch's pill: Islet's small clock card.
pub const CLOCK_MINI: Size = Size::new(340.0, 84.0, 34.0);
/// The small clock card of a stopwatch: wider, for its lap button.
pub const CLOCK_MINI_WATCH: Size = Size::new(400.0, 84.0, 34.0);
/// The pill while a download runs: the file, its bar, the percent and the size.
pub const DOWNLOAD_PILL: Size = Size::new(360.0, 36.0, 18.0);
/// The downloads' card: a head, then a row a download (at most [`DOWNLOAD_ROWS`] shown).
pub const fn downloads_card(rows: usize) -> Size {
    let n = if rows == 0 { 1 } else if rows > DOWNLOAD_ROWS { DOWNLOAD_ROWS } else { rows };
    Size::new(440.0, 52.0 + 60.0 * n as f32 + 12.0, 32.0)
}
pub const DOWNLOAD_ROWS: usize = 4;
/// The first click with nothing playing (or a right click): the clock card, with its Clipboard and Notes tabs.
pub const CLOCK_CARD: Size = Size::new(HUB_W, HEAD_H + 246.0, 38.0);
/// Quick paste: the texts to paste.
pub const PASTE: Size = Size::new(380.0, 270.0, 32.0);
/// The first click while music plays: the player.
pub const PLAYER: Size = Size::new(420.0, 184.0, 34.0);
/// The second click while music plays: the big island (lyrics).
pub const BIG: Size = Size::new(HUB_W, HEAD_H + 256.0, 38.0);
/// The width of the clock card and the big island off the Home tab: the row of tabs and buttons fits it at the same size as on Home.
pub const HUB_W: f32 = 574.0;
/// The row of tabs and buttons at the top of the clock card, the big island and Home: the same on every tab (its padding above and
/// below, and the row).
pub const HEAD_H: f32 = HEAD_TOP + HEAD_ROW + 14.0;
pub const HEAD_TOP: f32 = 16.0;
pub const HEAD_ROW: f32 = 40.0;
/// The island's padding at its sides and bottom on Home, and the gap between its cards.
pub const HOME_PAD: f32 = 20.0;
pub const HOME_GAP: f32 = 16.0;
/// Files dropped on the island: the devices to send them to.
/// (20 px margins; the files, the tools that fit them, "Open the office tools", the phone's QR, two devices: rows 36 high, 10 apart)
pub const SHARE: Size = Size::new(420.0, 324.0, 34.0);
/// An offer that came in: who sends what, Accept / Decline.
pub const OFFER: Size = Size::new(420.0, 148.0, 34.0);
/// The QR code for a phone: the code at the left, what to do and what came at the right.
pub const PHONE: Size = Size::new(440.0, 236.0, 36.0);
/// The Home tab (Islet's "Trang chủ"): the music card and the weather side by side, the app shortcuts under the music when there are
/// any.
pub const fn home(apps: bool) -> Size {
    Size::new(HOME_W, if apps { HOME_H + HOME_APPS_H } else { HOME_H }, 38.0)
}
pub const HOME_W: f32 = 740.0;
/// Padding, the row of tabs and buttons, the two cards.
pub const HOME_H: f32 = HEAD_H + HOME_CARD_H + HOME_PAD;
pub const HOME_CARD_H: f32 = 290.0;
/// The shortcuts' row under the music card, and the gap above it.
pub const HOME_APPS_H: f32 = HOME_GAP + 64.0;
/// The biggest of them: the window is made for it.
pub const LARGEST: Size = home(true);

/// Between the top of the screen and the island.
pub const TOP_GAP: f32 = 8.0;
/// Room around the biggest shape inside the window, for the spring's overshoot.
pub const ROOM: f32 = 16.0;
/// The spring's overshoot at most (the opening grows this much past its size, see [`ease_out_back`]).
pub const OVERSHOOT: f32 = 0.06;
/// How far from the middle a drag still snaps back to it (logical px).
pub const SNAP: f32 = 48.0;
/// How far the pointer moves (logical px) before a press is a drag, not a click.
pub const DRAG_START: f32 = 5.0;

/// Size in percent as a factor (an unknown value reads as Islet's 85 %).
pub fn factor(scale_pct: u8) -> f32 {
    use crate::settings::{SCALES, scale_index};
    SCALES[scale_index(scale_pct)] as f32 / 100.0
}

/// Match the dock at Islet's default speed, including its faster close.
pub fn duration_ms(speed_tenths: u8, opening: bool) -> u64 {
    let base = if opening { grow::OPEN_MS } else { grow::CLOSE_MS };
    u64::from(base) * 14 / u64::from(speed_tenths.clamp(5, 30))
}

/// Independent springs keep the dock's momentum when crossing a gap or releasing a press.
#[derive(Clone, Copy)]
pub(crate) struct Hover {
    over: magnify::Presence,
    down: magnify::Presence,
}

impl Hover {
    pub fn new() -> Self {
        let idle = magnify::Presence::new(magnify::FADE_MS);
        Self { over: idle, down: idle }
    }

    pub fn update(&mut self, target: f32, now: u64, duration: u32) -> f32 {
        for (motion, active) in [(&mut self.over, target > 0.), (&mut self.down, target < 0.)] {
            motion.set_duration(duration);
            if active { motion.enter(now); } else { motion.leave(now); }
        }
        (self.over.value(now) - self.down.value(now)).clamp(-1., 1.)
    }

    pub fn moving(&self, now: u64) -> bool {
        !self.over.settled(now) || !self.down.settled(now)
    }
}

/// The window around the island (logical px): as big as the biggest shape plus its overshoot and some room. The window never changes
/// size while the island moves: only the glass's shape and the window's region do.
pub fn window_size(k: f32) -> (f32, f32) {
    ((LARGEST.w * (1.0 + OVERSHOOT + 0.02) + ROOM * 2.0) * k, (TOP_GAP + LARGEST.h * (1.0 + OVERSHOOT + 0.02) + ROOM) * k)
}

/// CSS's `cubic-bezier(x1, y1, x2, y2)` at `t` (the curve from (0, 0) to (1, 1); y may pass 1 on the way).
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let at = |p1: f32, p2: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * p1 + 3.0 * u * s * s * p2 + s * s * s
    };
    let slope = |p1: f32, p2: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * p1 + 6.0 * u * s * (p2 - p1) + 3.0 * s * s * (1.0 - p2)
    };
    // the s whose x is t: Newton's steps, then halving if they stray
    let mut s = t;
    for _ in 0..8 {
        let d = slope(x1, x2, s);
        if d.abs() < 1e-6 {
            break;
        }
        let next = s - (at(x1, x2, s) - t) / d;
        if !(0.0..=1.0).contains(&next) {
            break;
        }
        s = next;
    }
    if (at(x1, x2, s) - t).abs() > 1e-4 {
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        s = t;
        for _ in 0..30 {
            if at(x1, x2, s) < t { lo = s } else { hi = s }
            s = (lo + hi) / 2.0;
        }
    }
    at(y1, y2, s)
}

/// Like the dock's panel::frame, settle into the smaller shape without overshooting.
pub fn ease_shrink(t: f32) -> f32 {
    spring::curve(t)
}

/// How visible the leaving and the coming content are at progress `t` (out, in).
///
/// A growth: the small content goes in the first third, the big one comes once the island is nearly grown.
///
/// A shrink, as Islet 1.0.8 swaps its views: the leaving content is gone at once (only the glass changes shape, so nothing is cut by
/// the edge closing in), and the new one fades in from the start, 25 ms in, over 250 ms of its 280 ms move, eased out
/// (`cubic-bezier(0.2, 0.7, 0.2, 1)`, its `Motion.EaseOut`); here as shares of the move, so the speed setting scales both alike.
pub fn fades(shrink: bool, t: f32) -> (f32, f32) {
    if shrink {
        let s = ((t - 25.0 / 280.0) / (250.0 / 280.0)).clamp(0.0, 1.0);
        (0.0, cubic_bezier(0.2, 0.7, 0.2, 1.0, s))
    } else {
        let reveal = (t - grow::CONTENT_FADE_START) / (1. - grow::CONTENT_FADE_START);
        (1. - magnify::ease_in_out(t * 3.), magnify::ease_in_out(reveal))
    }
}

/// A shrink: an ease out without overshoot.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Whether going from `a` to `b` is a growth (it gets the spring).
pub fn grows(a: Size, b: Size) -> bool {
    b.area() > a.area()
}

/// How far along a move is (0 to 1) after `elapsed_ms` of `duration_ms`.
pub fn progress(elapsed_ms: u64, duration_ms: u64) -> f32 {
    if duration_ms == 0 { 1.0 } else { (elapsed_ms as f32 / duration_ms as f32).clamp(0.0, 1.0) }
}

/// Use the dock's grow and panel curves for both the glass and its contents.
pub fn eased(a: Size, b: Size, t: f32) -> f32 {
    if grows(a, b) { grow::ease_out(t) } else { ease_shrink(t) }
}

/// The shape at the eased share `e` of the way from `a` to `b` (past 1 in the overshoot). The radius never exceeds half the height.
pub fn between(a: Size, b: Size, e: f32) -> Size {
    // past the end of a shrink (the spring's dip) the side dips by a share of at most 1.5 times its own size, not of the whole way:
    // the big island's height is many pills, and a dip measured on it would pinch the pill
    let lerp = |x: f32, y: f32| if e > 1.0 && y < x { y - (e - 1.0) * (x - y).min(1.5 * y) } else { x + (y - x) * e };
    let h = lerp(a.h, b.h).max(a.h.min(b.h) * 0.8);
    let w = lerp(a.w, b.w).max(a.w.min(b.w) * 0.8);
    Size { w, h, r: lerp(a.r, b.r).min(h / 2.0).max(0.0) }
}

/// The biggest the island gets during a move from `a` to `b`: the window's region is made this big for the whole move and fitted to
/// the island only when it has settled, so the region (a costly change for Windows) is set twice per move, not at every frame.
pub fn envelope(a: Size, b: Size) -> Size {
    let grow = 1.0 + OVERSHOOT;
    let big = Size { w: a.w.max(b.w * grow), h: a.h.max(b.h * grow), r: a.r.max(b.r) };
    Size { r: big.r.min(big.h / 2.0), ..big }
}

/// Where a shape is in the window (logical px: x, y, w, h): centred, below the gap.
pub fn in_window(s: Size, k: f32) -> [f32; 4] {
    let (ww, _) = window_size(k);
    [(ww - s.w) / 2.0, TOP_GAP * k, s.w, s.h]
}

/// The window's left edge (device px) for a monitor from `mon_left` to `mon_right` and a sideways offset from its middle.
pub fn window_left(mon_left: i32, mon_right: i32, window_w: i32, offset: i32) -> i32 {
    (mon_left + mon_right) / 2 - window_w / 2 + offset
}

/// Keeps a dragged offset (device px) on the monitor: the island's window stays inside it.
pub fn clamp_offset(offset: i32, mon_w: i32, window_w: i32) -> i32 {
    let max = ((mon_w - window_w) / 2).max(0);
    offset.clamp(-max, max)
}

/// Between the island and the edge of the screen at least (logical px).
pub const EDGE: f32 = 10.0;

/// How far the island must move sideways (device px) so that a shape `shape_w` wide (device px) at `offset` from the monitor's middle
/// stays on a monitor `mon_w` wide, `edge` from its sides: a pill left near the edge slides in as it opens (Islet's), and back.
pub fn slide_in(offset: i32, mon_w: i32, shape_w: i32, edge: i32) -> i32 {
    clamp_offset(offset, mon_w, shape_w + 2 * edge) - offset
}

/// The bubbles flowing into the island as it is dragged (`m` 0: beside it, 1: in it): how big they are then (a share of their size).
pub fn drop_scale(m: f32) -> f32 {
    1.0 - 0.6 * ease_out_cubic(m.clamp(0.0, 1.0))
}

/// Where a bubble's middle (`x`) goes as it flows into the island at `m`: to `into`, the middle of the pill's round end beside it.
pub fn drop_x(x: f32, into: f32, m: f32) -> f32 {
    x + (into - x) * ease_out_cubic(m.clamp(0.0, 1.0))
}

/// Where a drag that ends at `offset` (device px) leaves the island: back in the middle when it is near it.
pub fn snapped(offset: i32, dev: f32) -> i32 {
    if (offset.abs() as f32) < SNAP * dev { 0 } else { offset }
}

/// The pill under the pointer (`amount` 1) is a little bigger, about 3 %: 10 px wider and 2 px taller (the top stays); pressed
/// (`amount` -1) it is a little smaller. `k`: the size setting.
pub fn swollen(s: Size, amount: f32, k: f32) -> Size {
    if amount == 0.0 {
        return s;
    }
    let (dw, dh) = if amount > 0.0 { (10.0, 2.0) } else { (6.0, 1.5) };
    let w = s.w + dw * k * amount;
    let h = s.h + dh * k * amount;
    Size::new(w, h, (s.r * h / s.h.max(1.0)).min(h / 2.0))
}

/// The marquee: how far a text that is `text_w` wide (in a box narrower than it) has scrolled at `ms`, moving at `speed` px a
/// second, with `gap` between the end and the copy that follows it. Each turn rests a moment at the start, then sets off and slows
/// down again smoothly (Islet's), so it never jumps: the turn ends where the copy started, which is the start again.
pub fn marquee_offset(text_w: f32, gap: f32, speed: f32, ms: u64) -> f32 {
    const REST_MS: f64 = 1600.0;
    // (the time it takes to reach full speed, and to stop)
    const RAMP_S: f64 = 0.45;
    let d = (text_w + gap) as f64;
    let v = speed as f64;
    if d <= 0.0 || v <= 0.0 {
        return 0.0;
    }
    // a turn: the rest, then the run (a ramp up, the cruise, a ramp down: the same length as the run at full speed plus one ramp)
    let a = RAMP_S.min(d / v);
    let run = d / v + a;
    let turn = REST_MS / 1000.0 + run;
    let t = (ms as f64 / 1000.0) % turn - REST_MS / 1000.0;
    let x = if t <= 0.0 {
        0.0
    } else if t < a {
        v * t * t / (2.0 * a)
    } else if t <= run - a {
        v * (t - a / 2.0)
    } else {
        let r = (run - t).max(0.0);
        d - v * r * r / (2.0 * a)
    };
    x.clamp(0.0, d) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_setting_reads_as_a_factor() {
        assert_eq!(factor(100), 1.0);
        assert_eq!(factor(85), 0.85);
        assert_eq!(factor(0), 0.85);
        assert_eq!(factor(70), 0.8);
        assert_eq!(factor(130), 1.15);
        assert_eq!(factor(92), 0.9);
        assert_eq!(factor(93), 0.95);
        assert_eq!(PILL.at(0.5), Size::new(100.0, 18.0, 9.0));
    }

    #[test]
    fn faster_speeds_are_shorter() {
        assert_eq!(duration_ms(14, true), u64::from(grow::OPEN_MS));
        assert_eq!(duration_ms(14, false), u64::from(grow::CLOSE_MS));
        for opening in [true, false] {
            assert!(duration_ms(10, opening) > duration_ms(14, opening));
            assert!(duration_ms(18, opening) < duration_ms(14, opening));
        }
    }

    #[test]
    fn hover_reverses_without_jumping_and_respects_disabled_animations() {
        let mut h = Hover::new();
        let ms = magnify::FADE_MS;
        assert_eq!(h.update(1., 0, ms), 0.);
        let mid = h.update(1., 75, ms);
        assert!(mid > 0. && mid < 1.);
        assert_eq!(h.update(0., 75, ms), mid);
        assert!(h.moving(75));
        assert_eq!(h.update(0., 1000, ms), 0.);
        assert!(!h.moving(1000));
        assert_eq!(h.update(-1., 1001, 0), -1.);
        assert_eq!(h.update(1., 1002, 0), 1.);
        assert!(!h.moving(1002));
    }

    #[test]
    fn a_move_ends_where_it_was_going() {
        for (a, b) in [(PILL, FLASH_PILL), (FLASH_PILL, PILL), (MUSIC_PILL, FLASH_PILL), (FLASH_PILL, MUSIC_PILL), (PILL, CLOCK_CARD), (CLOCK_CARD, PILL), (MUSIC_PILL, PLAYER), (PLAYER, BIG), (BIG, MUSIC_PILL), (PILL, MUSIC_PILL)] {
            assert_eq!(between(a, b, eased(a, b, 0.0)), a);
            let end = between(a, b, eased(a, b, 1.0));
            assert!((end.w - b.w).abs() < 1e-3 && (end.h - b.h).abs() < 1e-3 && (end.r - b.r).abs() < 1e-3, "{a:?} -> {b:?}");
        }
        assert_eq!(progress(5, 0), 1.0);
        assert_eq!(progress(200, 400), 0.5);
    }

    #[test]
    fn the_dock_spring_settles_without_pinching_the_pill() {
        let peak = |a: Size, b: Size| (0..=200).map(|i| eased(a, b, i as f32 / 200.0)).fold(0.0f32, f32::max);
        let grow = peak(PILL, CLOCK_CARD);
        assert_eq!(grow, 1.);
        for t in [0.1, 0.25, 0.5, 0.9] {
            assert_eq!(eased(PILL, BIG, t), rf_win::dock::grow::ease_out(t));
            assert_eq!(eased(BIG, PILL, t), rf_win::dock::spring::curve(t));
        }
        let shrink = peak(CLOCK_CARD, PILL);
        assert!(shrink >= 1.0 && shrink < 1.01, "{shrink}");
        for big in [BIG, CLOCK_CARD, PLAYER, LARGEST] {
            let frames = (0..=200).map(|i| between(big, PILL, eased(big, PILL, i as f32 / 200.0)));
            let (w, h) = frames.fold((f32::MAX, f32::MAX), |(w, h), s| (w.min(s.w), h.min(s.h)));
            assert!(w >= PILL.w * 0.98 && h >= PILL.h * 0.98, "{big:?}: {w} x {h}");
        }
        // and it never goes backwards on the way
        let e: Vec<f32> = (0..=200).map(|i| ease_shrink(i as f32 / 200.0)).collect();
        assert!(e.windows(2).take_while(|w| w[0] < 1.0).all(|w| w[1] >= w[0] - 1e-6));
    }

    #[test]
    fn the_bezier_is_csss() {
        // a straight line is itself; the ends are exact; the middle of a symmetric ease is its middle
        for t in [0.1, 0.25, 0.5, 0.9] {
            assert!((cubic_bezier(0.0, 0.0, 1.0, 1.0, t) - t).abs() < 1e-3);
        }
        assert_eq!(cubic_bezier(0.22, 1.05, 0.32, 1.0, 0.0), 0.0);
        assert_eq!(cubic_bezier(0.22, 1.05, 0.32, 1.0, 1.0), 1.0);
        assert!((cubic_bezier(0.42, 0.0, 0.58, 1.0, 0.5) - 0.5).abs() < 1e-3);
        assert_eq!(ease_shrink(1.0 / 3.0), spring::curve(1.0 / 3.0));
    }

    #[test]
    fn a_shrink_swaps_content_as_islet_does() {
        // the leaving content is gone at once; the new one starts 25 ms in and is all there by the end
        for t in [0.0, 0.05, 0.5, 1.0] {
            assert_eq!(fades(true, t).0, 0.0);
        }
        assert_eq!(fades(true, 0.05).1, 0.0);
        assert!(fades(true, 0.3).1 > 0.5, "eased out: most of it early");
        assert_eq!(fades(true, 1.0).1, 1.0);
        // a growth keeps its cross-fade: the two never both show much at once
        assert_eq!(fades(false, 0.0), (1.0, 0.0));
        assert_eq!(fades(false, 1.0), (0.0, 1.0));
        assert!((0..=100).all(|i| {
            let (o, n) = fades(false, i as f32 / 100.0);
            o.min(n) < 0.05
        }));
    }

    #[test]
    fn every_frame_of_a_move_fits_its_envelope_and_the_window() {
        let (ww, wh) = window_size(1.0);
        for (a, b) in [(PILL, CLOCK_CARD), (CLOCK_CARD, PILL), (MUSIC_PILL, PLAYER), (PLAYER, BIG), (BIG, MUSIC_PILL), (WIDE_PILL, NOTICE), (PILL, FILE_RESULT), (FILE_RESULT, PILL), (PILL, SCREENSHOT_RESULT), (NOTICE, PILL), (BIG, CLOCK_CARD), (PILL, SHARE), (NOTICE, SHARE), (MUSIC_PILL, OFFER), (OFFER, NOTICE), (PILL, PASTE), (MUSIC_PILL, PASTE), (PASTE, CLOCK_CARD)] {
            let env = envelope(a, b);
            for i in 0..=40 {
                let s = between(a, b, eased(a, b, i as f32 / 40.0));
                assert!(s.w <= env.w + 1e-3 && s.h <= env.h + 1e-3, "{a:?} -> {b:?} at {i}");
                let g = in_window(s, 1.0);
                assert!(g[0] >= 0.0 && g[0] + g[2] <= ww && g[1] + g[3] <= wh);
            }
            let g = in_window(env, 1.0);
            assert!(g[0] >= 0.0 && g[0] + g[2] <= ww && g[1] + g[3] <= wh);
        }
    }

    #[test]
    fn file_cards_fit_two_rows_at_all_island_scales() {
        for step in 16..=23 {
            let k = step as f32 / 20.;
            for card in [FILE_RESULT, SCREENSHOT_RESULT] {
                let scaled = card.at(k);
                assert!(scaled.h >= (44. + 8. + 30. + 24.) * k);
                assert!(scaled.w - (36. + 12. + 36.) * k >= 250.);
                assert!(scaled.w <= window_size(k).0);
            }
        }
    }

    #[test]
    fn the_pill_is_round() {
        assert_eq!(PILL.r, PILL.h / 2.0);
        assert_eq!(MUSIC_PILL.r, MUSIC_PILL.h / 2.0);
        assert_eq!(WIDE_PILL.r, WIDE_PILL.h / 2.0);
        assert!(NOTICE.r <= NOTICE.h / 2.0);
    }

    #[test]
    fn a_drag_stays_on_the_monitor_and_snaps_to_the_middle() {
        assert_eq!(window_left(0, 1920, 400, 0), 760);
        assert_eq!(clamp_offset(5000, 1920, 400), 760);
        assert_eq!(clamp_offset(-5000, 1920, 400), -760);
        // a 200 px pill 800 px right of the middle of a 1920 px screen fits; a 460 px card there slides 80 px in (10 px from the edge)
        assert_eq!(slide_in(800, 1920, 200, 10), 0);
        assert_eq!(slide_in(800, 1920, 460, 10), -80);
        assert_eq!(slide_in(-800, 1920, 460, 10), 80);
        assert_eq!(slide_in(0, 1920, 460, 10), 0);
        assert_eq!(drop_scale(0.0), 1.0);
        assert!((drop_scale(1.0) - 0.4).abs() < 1e-6);
        assert_eq!(drop_x(100.0, 50.0, 1.0), 50.0);
        assert_eq!(drop_x(100.0, 50.0, 0.0), 100.0);
        assert_eq!(snapped(30, 1.0), 0);
        assert_eq!(snapped(-30, 1.5), 0);
        assert_eq!(snapped(300, 1.0), 300);
    }

    #[test]
    fn the_marquee_rests_then_runs_round() {
        let (w, gap, v) = (300.0, 40.0, 30.0);
        assert_eq!(marquee_offset(w, gap, v, 500), 0.0, "it rests first");
        // under way, at full speed
        let a = marquee_offset(w, gap, v, 4000);
        let b = marquee_offset(w, gap, v, 5000);
        assert!(((b - a) - 30.0).abs() < 1e-3, "{a} {b}");
        // it sets off gently: slower than full speed in the first frames
        let s0 = marquee_offset(w, gap, v, 1600 + 16);
        assert!(s0 > 0.0 && s0 < 30.0 * 0.016);
        // no step from one frame to the next anywhere in a turn, and back at the start after it
        let turn_ms = 1600 + (340.0 / 30.0 * 1000.0) as u64 + 450;
        let mut last = 0.0;
        for ms in (0..turn_ms).step_by(16) {
            let x = marquee_offset(w, gap, v, ms);
            assert!((x - last).abs() <= 30.0 * 0.016 + 1e-3, "jump at {ms}: {last} -> {x}");
            last = x;
        }
        assert!(marquee_offset(w, gap, v, turn_ms + 200) < 1e-3, "rests again at the start");
    }

    #[test]
    fn the_home_tab_is_the_largest_shape() {
        for s in [PILL, NOTICE, CLOCK_CARD, PASTE, PLAYER, BIG, SHARE, OFFER, PHONE, REC_SETUP, home(false)] {
            assert!(s.w <= LARGEST.w && s.h <= LARGEST.h, "{s:?}");
        }
        assert!(home(true).h > home(false).h);
    }

}
