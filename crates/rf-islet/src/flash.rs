//! The island's quick alerts (volume, brightness, battery): what shows on the resting pill for a moment. Pure: the time is an argument.

use rf_win::sysstatus::power::BatterySnapshot;

/// How long an alert stays (ms).
pub const SHOW_MS: u64 = 1500;

#[derive(Clone, Debug, PartialEq)]
pub enum Flash {
    Language(String),
    Ejected(char),
    Volume { percent: u8, muted: bool },
    Brightness { percent: u8 },
    /// The screen under the island takes no brightness commands.
    BrightnessUnsupported,
    /// A Bluetooth device that reports its battery just connected.
    Headset { name: String, battery: Option<u8> },
    /// The charger was plugged in or pulled out.
    Charger { plugged: bool, percent: Option<u8> },
}

pub fn wheel_alert(enabled: bool, flash: &Flash) -> bool {
    enabled || matches!(flash, Flash::BrightnessUnsupported)
}

/// The alert on show: a new one replaces it and starts the time again.
#[derive(Default)]
pub struct Slot {
    current: Option<(Flash, u64)>,
}

impl Slot {
    pub fn push(&mut self, f: Flash, now: u64) {
        self.current = Some((f, now));
    }

    pub fn active(&self, now: u64) -> Option<&Flash> {
        self.current.as_ref().filter(|(_, at)| now.saturating_sub(*at) < SHOW_MS).map(|(f, _)| f)
    }

    /// Invalidate once even when the content underneath has exactly the same size.
    pub fn expire(&mut self, now: u64) -> bool {
        if self.current.is_some() && self.active(now).is_none() {
            self.clear();
            return true;
        }
        false
    }

    pub fn clear(&mut self) {
        self.current = None;
    }
}

/// An alert is drawn only on the resting pill, never over a card or a notice that asks for an answer. It is not kept for later: when
/// its time is over it is gone, whatever the island was doing.
pub fn shown(active: Option<&Flash>, view_is_rest: bool, hidden: bool, notice_open: bool) -> Option<&Flash> {
    if view_is_rest && !hidden && !notice_open { active } else { None }
}

/// The bar of an alert (0.0 to 1.0): the volume (not while muted) and the brightness.
pub fn bar_fraction(f: &Flash) -> Option<f32> {
    match f {
        Flash::Volume { percent, muted: false } | Flash::Brightness { percent } => Some(f32::from(*percent).min(100.0) / 100.0),
        _ => None,
    }
}

/// The charger plugged in or pulled out between two readings (the first reading is no news; a machine without a battery has none).
pub fn charger_edge(before: Option<&BatterySnapshot>, now: &BatterySnapshot) -> Option<Flash> {
    let b = before?;
    if !b.present || !now.present || b.on_ac == now.on_ac {
        return None;
    }
    Some(Flash::Charger { plugged: now.on_ac, percent: now.percent })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rf_win::sysstatus::power::from_status;

    fn vol(p: u8) -> Flash {
        Flash::Volume { percent: p, muted: false }
    }

    #[test]
    fn a_flash_lasts_exactly_1500_ms() {
        let mut s = Slot::default();
        s.push(vol(50), 1000);
        assert!(s.active(2499).is_some());
        assert!(s.active(2500).is_none());
    }

    #[test]
    fn disabled_alerts_still_explain_an_unsupported_display() {
        assert!(!wheel_alert(false, &Flash::Volume { percent: 20, muted: false }));
        assert!(!wheel_alert(false, &Flash::Brightness { percent: 50 }));
        assert!(wheel_alert(false, &Flash::BrightnessUnsupported));
    }

    #[test]
    fn expiry_requests_exactly_one_redraw() {
        let mut slot = Slot::default();
        slot.push(vol(50), 10);
        assert!(!slot.expire(10 + SHOW_MS - 1));
        assert!(slot.expire(10 + SHOW_MS));
        assert!(!slot.expire(11 + SHOW_MS));
    }

    #[test]
    fn a_new_flash_replaces_and_restarts() {
        let mut s = Slot::default();
        s.push(vol(50), 0);
        s.push(vol(52), 1000);
        assert_eq!(s.active(2400), Some(&vol(52)));
        s.push(Flash::Brightness { percent: 40 }, 1200);
        assert_eq!(s.active(1300), Some(&Flash::Brightness { percent: 40 }));
    }

    #[test]
    fn it_is_shown_only_on_the_resting_pill() {
        let mut s = Slot::default();
        s.push(vol(50), 1000);
        let a = s.active(1200);
        assert!(shown(a, true, false, false).is_some());
        assert!(shown(a, false, false, false).is_none(), "a card is open");
        assert!(shown(a, true, true, false).is_none(), "the island is hidden");
        assert!(shown(a, true, false, true).is_none(), "a notice waits for an answer");
        // not kept for later: once its time is over it does not come back
        assert!(shown(s.active(2600), true, false, false).is_none());
    }

    #[test]
    fn a_muted_volume_has_no_bar_and_percent_is_the_bar() {
        assert_eq!(bar_fraction(&Flash::Volume { percent: 68, muted: true }), None);
        assert_eq!(bar_fraction(&vol(68)), Some(0.68));
        assert_eq!(bar_fraction(&Flash::Brightness { percent: 40 }), Some(0.40));
        assert_eq!(bar_fraction(&Flash::BrightnessUnsupported), None);
    }

    #[test]
    fn the_charger_is_news_only_when_it_changes() {
        let on_battery = from_status(0, 0, 55, 0, 3600);
        let plugged = from_status(1, 8, 55, 0, u32::MAX);
        let none = from_status(0, 128, 0, 0, 0);
        assert_eq!(charger_edge(None, &plugged), None, "the first reading");
        assert_eq!(charger_edge(Some(&on_battery), &plugged), Some(Flash::Charger { plugged: true, percent: Some(55) }));
        assert_eq!(charger_edge(Some(&plugged), &on_battery), Some(Flash::Charger { plugged: false, percent: Some(55) }));
        assert_eq!(charger_edge(Some(&plugged), &plugged), None);
        assert_eq!(charger_edge(Some(&none), &plugged), None, "no battery before");
    }
}
