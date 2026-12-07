//! What runs on the island at the same time (Islet's rule: ONE main island and at most two bubbles beside it). Pure and tested.
//!
//! A running timer, a running stopwatch, the music and the downloads are the island's activities. The first one (in that order, or the one the user
//! put there by clicking its bubble) is the pill; the others are small bubbles beside it, the first on the right, the second on the
//! left. A click on a bubble swaps it with the pill. So music never hides a timer that is running.

/// One activity on the island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// A screen recording (or its countdown): before everything else.
    Record,
    Timer,
    Stopwatch,
    Music,
    /// HyperDownload's downloads (after the others: beside music or a clock it is a bubble).
    Download,
}

/// The bubbles beside the pill at most.
pub const MAX_BUBBLES: usize = 2;

/// The pill's activity (`None`: only the time) and the bubbles', from the activities running (in their order) and the one picked.
pub fn arrange(running: &[Act], picked: Option<Act>) -> (Option<Act>, Vec<Act>) {
    let main = picked.filter(|p| running.contains(p)).or_else(|| running.first().copied());
    let bubbles = running.iter().copied().filter(|a| Some(*a) != main).take(MAX_BUBBLES).collect();
    (main, bubbles)
}

/// Where the bubbles go beside the pill (x, y, w, h; any unit): the first on the right, the second on the left, `gap` from it and
/// centred on its height.
pub fn bubble_rects(pill: [f32; 4], sizes: &[(f32, f32)], gap: f32) -> Vec<[f32; 4]> {
    sizes
        .iter()
        .take(MAX_BUBBLES)
        .enumerate()
        .map(|(i, &(w, h))| {
            let y = pill[1] + (pill[3] - h) / 2.0;
            let x = if i == 0 { pill[0] + pill[2] + gap } else { pill[0] - gap - w };
            [x, y, w, h]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_timer_is_not_hidden_by_the_music() {
        let all = [Act::Timer, Act::Music];
        assert_eq!(arrange(&all, None), (Some(Act::Timer), vec![Act::Music]));
        assert_eq!(arrange(&all, Some(Act::Music)), (Some(Act::Music), vec![Act::Timer]));
        // what was picked and stopped gives the place back
        assert_eq!(arrange(&[Act::Timer], Some(Act::Music)), (Some(Act::Timer), vec![]));
        assert_eq!(arrange(&[], None), (None, vec![]));
        let three = [Act::Timer, Act::Stopwatch, Act::Music];
        assert_eq!(arrange(&three, Some(Act::Music)), (Some(Act::Music), vec![Act::Timer, Act::Stopwatch]));
    }

    #[test]
    fn bubbles_sit_right_then_left() {
        let r = bubble_rects([100.0, 10.0, 200.0, 36.0], &[(36.0, 36.0), (50.0, 30.0)], 8.0);
        assert_eq!(r, vec![[308.0, 10.0, 36.0, 36.0], [42.0, 13.0, 50.0, 30.0]]);
    }
}
