//! Wi-Fi and Bluetooth coming and going (Islet's connectivity notices): which networks and devices are connected is watched, and a
//! change is told once it has held for a moment (a network that drops and comes back while it roams, or a device that blinks while
//! it pairs, tells nothing). Pure: the island gives each reading and asks for the changes that have settled.

use std::collections::BTreeSet;

/// How long a change holds before it is told (ms): Wi-Fi changes in steps while it roams, Bluetooth faster.
pub const WIFI_SETTLE: u64 = 1500;
pub const BLUETOOTH_SETTLE: u64 = 700;

#[derive(Debug, Default)]
pub struct Edges {
    /// What was last told (`None` until the first reading, which tells nothing).
    told: Option<BTreeSet<String>>,
    /// The newest reading, and since when it is so.
    seen: BTreeSet<String>,
    since: u64,
}

impl Edges {
    /// A reading: the names connected now.
    pub fn observe(&mut self, now_on: impl IntoIterator<Item = String>, now: u64) {
        let set: BTreeSet<String> = now_on.into_iter().filter(|n| !n.trim().is_empty()).collect();
        if self.told.is_none() {
            self.told = Some(set.clone());
            self.seen = set;
            return;
        }
        if set != self.seen {
            self.seen = set;
            self.since = now;
        }
    }

    /// The changes that have held for `settle` ms, each once: a name and whether it came (true) or went.
    pub fn settled(&mut self, now: u64, settle: u64) -> Vec<(String, bool)> {
        let Some(told) = &self.told else { return Vec::new() };
        if *told == self.seen || now.saturating_sub(self.since) < settle {
            return Vec::new();
        }
        let mut out: Vec<(String, bool)> = told.difference(&self.seen).map(|n| (n.clone(), false)).collect();
        out.extend(self.seen.difference(told).map(|n| (n.clone(), true)));
        self.told = Some(self.seen.clone());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_first_reading_tells_nothing_and_a_change_is_told_once_it_holds() {
        let mut e = Edges::default();
        e.observe(s(&["Home"]), 0);
        assert!(e.settled(5000, WIFI_SETTLE).is_empty());
        e.observe(s(&[]), 10_000);
        assert!(e.settled(10_500, WIFI_SETTLE).is_empty());
        assert_eq!(e.settled(11_500, WIFI_SETTLE), vec![("Home".to_string(), false)]);
        assert!(e.settled(12_000, WIFI_SETTLE).is_empty());
        e.observe(s(&["Office"]), 20_000);
        assert_eq!(e.settled(22_000, WIFI_SETTLE), vec![("Office".to_string(), true)]);
    }

    #[test]
    fn a_blink_tells_nothing() {
        let mut e = Edges::default();
        e.observe(s(&["Buds"]), 0);
        e.observe(s(&[]), 1000);
        e.observe(s(&["Buds"]), 1300);
        assert!(e.settled(5000, BLUETOOTH_SETTLE).is_empty());
    }

    #[test]
    fn several_devices_come_and_go_together() {
        let mut e = Edges::default();
        e.observe(s(&["Mouse", "Buds"]), 0);
        e.observe(s(&["Mouse", "Keyboard"]), 100);
        assert_eq!(e.settled(900, BLUETOOTH_SETTLE), vec![("Buds".to_string(), false), ("Keyboard".to_string(), true)]);
    }
}
