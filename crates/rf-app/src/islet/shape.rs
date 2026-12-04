//! The island's shape, pure (no window is touched here): its two sizes, the easing between them, the window that holds it, and where
//! a drag along the top of the screen leaves it. Lengths are logical px at 100 % unless said otherwise; `k` is Settings › Islet › Size
//! as a factor (85 % = 0.85), `dev` the monitor's device px per logical px.

/// The resting pill (Islet's collapsed island).
pub const PILL: (f32, f32) = (200.0, 36.0);
/// The open card (the big island; later stages fill it).
pub const CARD: (f32, f32) = (380.0, 150.0);
/// The open card's corner radius.
pub const CARD_RADIUS: f32 = 32.0;
/// Between the top of the screen and the island.
pub const TOP_GAP: f32 = 8.0;
/// Room around the open card inside the window, for the spring's overshoot.
pub const ROOM: f32 = 16.0;
/// How far from the middle a drag still snaps back to it (logical px).
pub const SNAP: f32 = 48.0;
/// How far the pointer moves (logical px) before a press is a drag, not a click.
pub const DRAG_START: f32 = 5.0;

/// Size in percent as a factor (an unknown value reads as Islet's 85 %).
pub fn factor(scale_pct: u8) -> f32 {
    let p = if (50..=200).contains(&scale_pct) { scale_pct } else { 85 };
    p as f32 / 100.0
}

/// How long the island takes to open or close: Islet's speeds 1.0x, 1.4x (default) and 1.8x of a 560 ms base.
pub fn duration_ms(speed_tenths: u8) -> u64 {
    let s = speed_tenths.clamp(5, 30) as u64;
    560 * 10 / s
}

/// The window around the island (logical px): as wide as the open card plus its overshoot and some room, as tall as the gap, the
/// card and the room. The window never changes size while the island moves: only the glass's shape and the window's region do.
pub fn window_size(k: f32) -> (f32, f32) {
    ((CARD.0 * 1.08 + ROOM * 2.0) * k, (TOP_GAP + CARD.1 * 1.08 + ROOM) * k)
}

/// The spring of the opening: a quick ease out with a little overshoot (Islet's island bounces as it grows).
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.25;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// The closing: an ease out without overshoot.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// How open the island is (0 the pill, 1 the card; a little over 1 in the overshoot) at `elapsed_ms` of a move from `from` to `to`
/// that takes `duration_ms`.
pub fn openness(from: f32, to: f32, elapsed_ms: u64, duration_ms: u64) -> f32 {
    if duration_ms == 0 {
        return to;
    }
    let t = elapsed_ms as f32 / duration_ms as f32;
    let e = if to > from { ease_out_back(t) } else { ease_out_cubic(t) };
    from + (to - from) * e
}

/// Whether a move that started `elapsed_ms` ago is over.
pub fn settled(elapsed_ms: u64, duration_ms: u64) -> bool {
    elapsed_ms >= duration_ms
}

/// The island at openness `p`: width, height and corner radius (logical px, `k` applied).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub w: f32,
    pub h: f32,
    pub r: f32,
}

pub fn frame(p: f32, k: f32) -> Frame {
    let lerp = |a: f32, b: f32| a + (b - a) * p;
    let w = lerp(PILL.0, CARD.0) * k;
    let h = lerp(PILL.1, CARD.1).max(PILL.1 * 0.8) * k;
    // a pill while small; the card's radius once open (never more than half the height)
    let r = (lerp(PILL.1 / 2.0, CARD_RADIUS) * k).min(h / 2.0);
    Frame { w, h, r }
}

/// How open the island gets at most during a move from `from` to `to` (the opening's spring overshoots a little): the window's region
/// is made this big for the whole move and fitted to the island only when it has settled, so the region (a costly change for Windows)
/// is set twice per move, not at every frame.
pub fn envelope(from: f32, to: f32) -> f32 {
    if to > from { to + 0.06 } else { from.max(to) }
}

/// Where the glass is in the window (logical px: x, y, w, h): centred, below the gap.
pub fn glass_in_window(f: Frame, k: f32) -> [f32; 4] {
    let (ww, _) = window_size(k);
    [(ww - f.w) / 2.0, TOP_GAP * k, f.w, f.h]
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

/// Where a drag that ends at `offset` (device px) leaves the island: back in the middle when it is near it.
pub fn snapped(offset: i32, dev: f32) -> i32 {
    if (offset.abs() as f32) < SNAP * dev { 0 } else { offset }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_setting_reads_as_a_factor() {
        assert_eq!(factor(100), 1.0);
        assert_eq!(factor(85), 0.85);
        assert_eq!(factor(0), 0.85);
    }

    #[test]
    fn faster_speeds_are_shorter() {
        assert_eq!(duration_ms(10), 560);
        assert_eq!(duration_ms(14), 400);
        assert!(duration_ms(18) < duration_ms(14));
    }

    #[test]
    fn the_move_ends_where_it_was_going() {
        assert_eq!(openness(0.0, 1.0, 0, 400), 0.0);
        assert!((openness(0.0, 1.0, 400, 400) - 1.0).abs() < 1e-5);
        assert!((openness(1.0, 0.0, 400, 400)).abs() < 1e-5);
        // the opening overshoots a little on the way, the closing never goes below the pill
        let peak = (0..=40).map(|i| openness(0.0, 1.0, i * 10, 400)).fold(0.0f32, f32::max);
        assert!(peak > 1.0 && peak < 1.08);
        assert!((0..=40).all(|i| openness(1.0, 0.0, i * 10, 400) >= -1e-5));
        assert_eq!(openness(0.0, 1.0, 5, 0), 1.0);
    }

    #[test]
    fn the_pill_is_round_and_the_card_fits_its_window() {
        let pill = frame(0.0, 1.0);
        assert_eq!((pill.w, pill.h, pill.r), (PILL.0, PILL.1, PILL.1 / 2.0));
        let card = frame(1.0, 1.0);
        assert_eq!(card.r, CARD_RADIUS);
        // the overshoot still fits
        let over = frame(1.08, 1.0);
        let g = glass_in_window(over, 1.0);
        let (ww, wh) = window_size(1.0);
        assert!(g[0] >= 0.0 && g[0] + g[2] <= ww && g[1] + g[3] <= wh);
    }

    #[test]
    fn the_envelope_holds_every_frame_of_a_move() {
        for (from, to) in [(0.0, 1.0), (1.0, 0.0), (0.4, 1.0), (0.7, 0.0)] {
            let e = envelope(from, to);
            assert!((0..=50).all(|i| openness(from, to, i * 10, 400) <= e + 1e-4), "{from} -> {to}");
        }
    }

    #[test]
    fn a_drag_stays_on_the_monitor_and_snaps_to_the_middle() {
        assert_eq!(window_left(0, 1920, 400, 0), 760);
        assert_eq!(clamp_offset(5000, 1920, 400), 760);
        assert_eq!(clamp_offset(-5000, 1920, 400), -760);
        assert_eq!(snapped(30, 1.0), 0);
        assert_eq!(snapped(-30, 1.5), 0);
        assert_eq!(snapped(300, 1.0), 300);
    }
}
