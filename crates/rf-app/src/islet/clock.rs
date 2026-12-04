//! The clock card's timer, stopwatch (with laps) and alarms, and the rule for the low-battery card: pure (the time is an argument),
//! tested.

use serde::{Deserialize, Serialize};

/// The timer's quick lengths (minutes), as Islet offered them.
pub const PRESETS_MIN: [u64; 4] = [1, 5, 10, 25];

/// A countdown. Not running: `left_ms` is what is left. Running: it ends at `ends_at` (ms on the island's clock).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Timer {
    /// What it was set to (0: no timer).
    pub set_ms: u64,
    pub left_ms: u64,
    pub ends_at: Option<u64>,
}

impl Timer {
    #[cfg(test)]
    pub fn set(minutes: u64) -> Timer {
        let ms = minutes * 60_000;
        Timer { set_ms: ms, left_ms: ms, ends_at: None }
    }

    /// Adds a preset to a timer: a running or paused one gets longer, an empty one starts at it.
    pub fn add(self, minutes: u64, now: u64) -> Timer {
        let ms = minutes * 60_000;
        match self.ends_at {
            Some(end) => Timer { set_ms: self.set_ms + ms, left_ms: 0, ends_at: Some(end + ms) },
            None => Timer { set_ms: self.set_ms + ms, left_ms: self.left_ms + ms, ends_at: None }.start(now),
        }
    }

    pub fn is_set(&self) -> bool {
        self.set_ms > 0
    }

    pub fn running(&self) -> bool {
        self.ends_at.is_some()
    }

    pub fn left(&self, now: u64) -> u64 {
        match self.ends_at {
            Some(end) => end.saturating_sub(now),
            None => self.left_ms,
        }
    }

    pub fn start(self, now: u64) -> Timer {
        if self.left_ms == 0 || self.running() {
            return self;
        }
        Timer { ends_at: Some(now + self.left_ms), left_ms: 0, ..self }
    }

    pub fn pause(self, now: u64) -> Timer {
        match self.ends_at {
            Some(_) => Timer { left_ms: self.left(now), ends_at: None, ..self },
            None => self,
        }
    }

    /// Whether it ran out at or before `now` (and was running).
    pub fn rang(&self, now: u64) -> bool {
        self.ends_at.is_some_and(|end| now >= end)
    }

    /// The share that is left (1 at the start, 0 at the end).
    #[cfg(test)]
    pub fn share_left(&self, now: u64) -> f32 {
        if self.set_ms == 0 { 0.0 } else { self.left(now) as f32 / self.set_ms as f32 }
    }
}

/// A stopwatch: what it had counted before, and since when it counts again (when running).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Stopwatch {
    pub counted_ms: u64,
    pub since: Option<u64>,
}

impl Stopwatch {
    pub fn running(&self) -> bool {
        self.since.is_some()
    }

    pub fn shown(&self, now: u64) -> u64 {
        self.counted_ms + self.since.map_or(0, |s| now.saturating_sub(s))
    }

    pub fn toggle(self, now: u64) -> Stopwatch {
        match self.since {
            Some(_) => Stopwatch { counted_ms: self.shown(now), since: None },
            None => Stopwatch { since: Some(now), ..self },
        }
    }

    pub fn is_used(&self) -> bool {
        self.running() || self.counted_ms > 0
    }
}

/// The most laps a stopwatch keeps.
pub const MAX_LAPS: usize = 99;

/// The stopwatch's laps (each the stopwatch's time when it was marked): how many, and how long the last one took.
pub fn last_lap(laps: &[u64]) -> Option<(usize, u64)> {
    let last = *laps.last()?;
    let before = if laps.len() >= 2 { laps[laps.len() - 2] } else { 0 };
    Some((laps.len(), last.saturating_sub(before)))
}

/// The most alarms (as Islet's clock card).
pub const MAX_ALARMS: usize = 4;
/// "Snooze" puts off a ringing timer or alarm by this much (a timer of it).
pub const SNOOZE_MIN: u64 = 5;

/// An alarm: rings every day at its time while it is on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alarm {
    pub hour: u8,
    pub minute: u8,
    pub on: bool,
    /// The day it last rang ("2026-12-05"), so a minute rings once.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rang_on: String,
}

impl Alarm {
    pub fn new(hour: u8, minute: u8) -> Alarm {
        Alarm { hour: hour % 24, minute: minute % 60, on: true, rang_on: String::new() }
    }

    /// "07:30".
    pub fn text(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

/// The alarm that rings now (`today` and the local hour and minute), marked as rung today; `None` when none does.
pub fn due(alarms: &mut [Alarm], today: &str, hour: u8, minute: u8) -> Option<usize> {
    let i = alarms.iter().position(|a| a.on && a.hour == hour && a.minute == minute && a.rang_on != today)?;
    alarms[i].rang_on = today.to_string();
    Some(i)
}

/// A time moved by `by` minutes, round the day.
pub fn stepped(hour: u8, minute: u8, by: i32) -> (u8, u8) {
    let m = (i32::from(hour) * 60 + i32::from(minute) + by).rem_euclid(24 * 60);
    ((m / 60) as u8, (m % 60) as u8)
}

/// The alarms as kept on disk (a list; anything unreadable reads as none, more than [`MAX_ALARMS`] are cut).
pub fn alarms_from_json(json: &str) -> Vec<Alarm> {
    let mut all: Vec<Alarm> = serde_json::from_str(json).unwrap_or_default();
    all.truncate(MAX_ALARMS);
    for a in &mut all {
        a.hour %= 24;
        a.minute %= 60;
    }
    all
}

/// "4:05", "1:02:03" (a timer).
pub fn countdown_text(ms: u64) -> String {
    // (a timer shows the second it is in: 4.2 s left reads 0:05)
    let s = ms.div_ceil(1000);
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// "0:04.2", "12:03.9" (a stopwatch, with tenths).
pub fn stopwatch_text(ms: u64) -> String {
    let s = ms / 1000;
    let tenth = ms / 100 % 10;
    if s >= 3600 { format!("{}:{:02}:{:02}.{tenth}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}.{tenth}", s / 60, s % 60) }
}

/// Islet's low-battery line.
pub const LOW_PERCENT: u8 = 15;

/// Whether the low-battery card shows now for one battery (the PC's or a device's), and the new "already told" mark: once when the
/// level goes down to [`LOW_PERCENT`] while not charging, then not again until it has been back above it (charged).
pub fn low_battery(percent: Option<u8>, charging: bool, told: bool) -> (bool, bool) {
    match percent {
        Some(p) if p <= LOW_PERCENT && !charging => (!told, true),
        Some(p) if p > LOW_PERCENT => (false, false),
        // charging while low: stays told (no card while it charges back up)
        _ => (false, told),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_counts_down_pauses_and_rings() {
        let t = Timer::set(5).start(1000);
        assert!(t.running());
        assert_eq!(t.left(61_000), 240_000);
        let p = t.pause(61_000);
        assert!(!p.running());
        assert_eq!(p.left(999_999), 240_000);
        let r = p.start(100_000);
        assert!(!r.rang(339_999));
        assert!(r.rang(340_000));
        assert_eq!(r.left(400_000), 0);
        assert!((Timer::set(10).share_left(0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn presets_add_up() {
        let t = Timer::default().add(5, 0);
        assert!(t.running() && t.left(0) == 300_000);
        let t = t.add(1, 60_000);
        assert_eq!(t.left(60_000), 300_000);
        assert_eq!(t.set_ms, 360_000);
    }

    #[test]
    fn the_stopwatch_keeps_what_it_counted() {
        let s = Stopwatch::default().toggle(1000);
        assert_eq!(s.shown(3500), 2500);
        let s = s.toggle(3500);
        assert_eq!(s.shown(99_999), 2500);
        let s = s.toggle(10_000);
        assert_eq!(s.shown(11_000), 3500);
    }

    #[test]
    fn laps_tell_how_long_the_last_one_took() {
        assert_eq!(last_lap(&[]), None);
        assert_eq!(last_lap(&[4_000]), Some((1, 4_000)));
        assert_eq!(last_lap(&[4_000, 10_500]), Some((2, 6_500)));
    }

    #[test]
    fn an_alarm_rings_once_on_its_minute_while_it_is_on() {
        let mut all = vec![Alarm::new(7, 30), Alarm { on: false, ..Alarm::new(8, 0) }];
        assert_eq!(due(&mut all, "2026-12-05", 7, 29), None);
        assert_eq!(due(&mut all, "2026-12-05", 7, 30), Some(0));
        assert_eq!(due(&mut all, "2026-12-05", 7, 30), None);
        assert_eq!(due(&mut all, "2026-12-06", 7, 30), Some(0));
        assert_eq!(due(&mut all, "2026-12-06", 8, 0), None);
        assert_eq!(all[0].text(), "07:30");
    }

    #[test]
    fn an_alarms_time_steps_round_the_day() {
        assert_eq!(stepped(23, 58, 5), (0, 3));
        assert_eq!(stepped(0, 2, -5), (23, 57));
        assert_eq!(stepped(7, 30, 60), (8, 30));
    }

    #[test]
    fn alarms_read_from_disk_are_few_and_sane() {
        let json = r#"[{"hour":7,"minute":30,"on":true},{"hour":30,"minute":75,"on":false},{"hour":1,"minute":0,"on":true},{"hour":2,"minute":0,"on":true},{"hour":3,"minute":0,"on":true}]"#;
        let all = alarms_from_json(json);
        assert_eq!(all.len(), MAX_ALARMS);
        assert_eq!((all[1].hour, all[1].minute), (6, 15));
        assert!(alarms_from_json("not json").is_empty());
    }

    #[test]
    fn times_are_written_like_a_clock() {
        assert_eq!(countdown_text(4200), "0:05");
        assert_eq!(countdown_text(300_000), "5:00");
        assert_eq!(countdown_text(3_723_000), "1:02:03");
        assert_eq!(stopwatch_text(4_250), "0:04.2");
        assert_eq!(stopwatch_text(3_723_900), "1:02:03.9");
    }

    #[test]
    fn the_low_battery_card_shows_once_per_discharge() {
        assert_eq!(low_battery(Some(40), false, false), (false, false));
        assert_eq!(low_battery(Some(15), false, false), (true, true));
        assert_eq!(low_battery(Some(12), false, true), (false, true));
        assert_eq!(low_battery(Some(12), true, true), (false, true));
        assert_eq!(low_battery(Some(30), true, true), (false, false));
        assert_eq!(low_battery(Some(14), false, false), (true, true));
        assert_eq!(low_battery(None, false, true), (false, true));
    }
}
