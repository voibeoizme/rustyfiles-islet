//! Making room for other windows (Settings › Islet › "Step aside for other windows", Islet's "Nhường chỗ"): while the island rests,
//! a window in front that reaches the island's place (a maximised one, say) makes the island tuck itself away up the edge of the
//! screen, so it covers nothing. Resting the pointer on the top edge of the screen brings it back for as long as the pointer stays
//! there or on the island. Pure: the island asks [`Room::step`] on each look (four times a second) and hides while it says so.

/// How long the pointer rests on the top edge before the tucked island comes back (ms).
pub const EDGE_DWELL: u64 = 250;
/// How long the island stays out after the pointer leaves it (ms).
pub const LINGER: u64 = 600;
/// The band at the top of the screen that brings the island back (device px).
pub const EDGE: i32 = 3;

/// A rectangle in device px, `[left, top, right, bottom)`.
pub type Box4 = [i32; 4];

/// Whether two rectangles share at least one pixel.
pub fn overlaps(a: Box4, b: Box4) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Room {
    /// The island is out until then (ms), whatever is in front.
    shown_until: u64,
    /// Since when the pointer rests on the top edge.
    edge_since: Option<u64>,
    /// The island came back from the edge: the band down to its bottom keeps it out.
    edge_reveal: bool,
}

/// What one look sees.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub now: u64,
    /// The monitor the island stands on.
    pub monitor: Box4,
    /// Where the island's pill is (shown or not).
    pub pill: Box4,
    /// The pointer, when it can be read.
    pub pointer: Option<(i32, i32)>,
    /// The window in front, when it is someone else's ordinary window (not the desktop, not the island itself).
    pub front: Option<Box4>,
    /// The island is tucked away now.
    pub tucked: bool,
}

impl Room {
    /// Whether the island should be tucked away after this look.
    pub fn step(&mut self, l: Look) -> bool {
        if l.now >= self.shown_until {
            self.edge_reveal = false;
        }
        if let Some((x, y)) = l.pointer {
            let in_x = x >= l.monitor[0] && x < l.monitor[2] && y >= l.monitor[1];
            let at_edge = in_x && y < l.monitor[1] + EDGE;
            let on_pill = !l.tucked && overlaps(l.pill, [x, y, x + 1, y + 1]);
            let in_band = self.edge_reveal && in_x && y < l.pill[3].max(l.monitor[1] + EDGE);
            if on_pill || in_band {
                self.shown_until = l.now + LINGER;
            } else if at_edge && l.tucked {
                let since = *self.edge_since.get_or_insert(l.now);
                if l.now.saturating_sub(since) >= EDGE_DWELL {
                    self.shown_until = l.now + LINGER;
                    self.edge_reveal = true;
                }
            }
            if !at_edge {
                self.edge_since = None;
            }
        }
        l.now >= self.shown_until && l.front.is_some_and(|f| overlaps(f, l.pill))
    }

    /// The island is not resting (or the setting is off): nothing to remember.
    pub fn reset(&mut self) {
        *self = Room::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: Box4 = [0, 0, 1920, 1080];
    const PILL: Box4 = [860, 8, 1060, 44];

    fn look(now: u64, pointer: Option<(i32, i32)>, front: Option<Box4>, tucked: bool) -> Look {
        Look { now, monitor: MON, pill: PILL, pointer, front, tucked }
    }

    #[test]
    fn a_maximised_window_tucks_the_island_and_a_small_one_does_not() {
        let mut r = Room::default();
        assert!(r.step(look(1000, Some((500, 500)), Some([0, 0, 1920, 1040]), false)));
        assert!(!r.step(look(1250, Some((500, 500)), Some([100, 200, 800, 700]), true)));
        assert!(!r.step(look(1500, None, None, false)));
    }

    #[test]
    fn the_pointer_resting_on_the_top_edge_brings_it_back_while_it_stays_near() {
        let mut r = Room::default();
        let full = Some([0, 0, 1920, 1040]);
        assert!(r.step(look(1000, Some((900, 1)), full, true)));
        // (not yet: the pointer has to rest there a moment)
        assert!(!r.step(look(1000 + EDGE_DWELL, Some((900, 1)), full, true)));
        // it stays out while the pointer is in the band down to the pill, or on the pill
        assert!(!r.step(look(1500, Some((300, 30)), full, false)));
        assert!(!r.step(look(2000, Some((900, 20)), full, false)));
        // and goes away a moment after the pointer leaves
        assert!(!r.step(look(2250, Some((900, 600)), full, false)));
        assert!(r.step(look(2000 + LINGER + 1, Some((900, 600)), full, false)));
    }

    #[test]
    fn rectangles_overlap_only_when_they_share_a_pixel() {
        assert!(overlaps([0, 0, 10, 10], [9, 9, 20, 20]));
        assert!(!overlaps([0, 0, 10, 10], [10, 0, 20, 10]));
    }
}
