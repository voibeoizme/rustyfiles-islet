//! What the idle island shows: the items in the user's order, the text of each, and the pure rules that change the list. Pure.

use chrono::NaiveDate;
use rf_win::sysstatus::power::BatterySnapshot;

use crate::settings::{IdleLayout, REST_IDS, RestEntry};
use crate::t;

/// The longest own line, in characters.
pub const TEXT_MAX: usize = 40;
/// The widest the idle island gets (logical px at 100 %).
pub const MAX_W: f32 = 560.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestItem {
    Weather,
    Time,
    Date,
    Lunar,
    Battery,
    Countdown,
    Text,
}

impl RestItem {
    pub const ALL: [RestItem; 7] = [RestItem::Weather, RestItem::Time, RestItem::Date, RestItem::Lunar, RestItem::Battery, RestItem::Countdown, RestItem::Text];

    /// The id kept in the settings (one of [`REST_IDS`]).
    pub fn id(self) -> &'static str {
        REST_IDS[Self::ALL.iter().position(|i| *i == self).unwrap_or(0)]
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Weather => t!("Weather"),
            Self::Time => t!("Time"),
            Self::Date => t!("Date"),
            Self::Lunar => t!("Lunar date"),
            Self::Battery => t!("Battery"),
            Self::Countdown => t!("Day countdown"),
            Self::Text => t!("Custom text"),
        }
    }

    pub fn from_id(id: &str) -> Option<RestItem> {
        REST_IDS.iter().position(|i| *i == id).map(|p| Self::ALL[p])
    }
}

/// The items to draw, in order: those that are on and have something to show (`has`); with none, the time.
pub fn visible(list: &[RestEntry], has: impl Fn(RestItem) -> bool) -> Vec<RestItem> {
    let v: Vec<RestItem> = list.iter().filter(|e| e.on).filter_map(|e| RestItem::from_id(&e.id)).filter(|i| has(*i)).collect();
    if v.is_empty() { vec![RestItem::Time] } else { v }
}

/// Keep related items together, ordering the groups by their first visible item.
pub(crate) fn groups(layout: IdleLayout, items: &[(RestItem, String)]) -> Vec<Vec<usize>> {
    let battery = items.iter().any(|(item, _)| *item == RestItem::Battery);
    let mut slots = [None; 3];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, (item, _)) in items.iter().enumerate() {
        let slot = match item {
            RestItem::Battery if layout != IdleLayout::Single => 2,
            RestItem::Weather if layout == IdleLayout::Three || (layout == IdleLayout::Two && !battery) => 1,
            _ => 0,
        };
        let index = *slots[slot].get_or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[index].push(i);
    }
    groups
}

/// Keep the gaps constant as the whole island grows on hover or changes width.
pub(crate) fn pill_frames([left, top, width, height]: [f32; 4], natural: &[f32], gap: f32) -> Vec<[f32; 4]> {
    let available = width - gap * natural.len().saturating_sub(1) as f32;
    let ratio = available / natural.iter().sum::<f32>().max(1.);
    let mut x = left;
    natural.iter().map(|w| {
        let frame = [x, top, w * ratio, height];
        x += frame[2] + gap;
        frame
    }).collect()
}

/// Extend facing edges until the round caps overlap. The outside edges and text centres
/// stay in place as the glass separates during the last part of the collapse.
pub(crate) fn split_frames(base: &[[f32; 4]], gap: f32, progress: f32, hover: &[f32; 3], k: f32) -> Vec<[f32; 4]> {
    let t = progress.clamp(0., 1.);
    let joined = 1. - t * t * (3. - 2. * t);
    base.iter().enumerate().map(|(i, &[x, y, w, h])| {
        let reach = (gap + h) * 0.5 * joined;
        let left = if i > 0 { reach } else { 0. };
        let right = if i + 1 < base.len() { reach } else { 0. };
        let amount = hover[i];
        let dw = amount * k * if amount > 0. { 6. } else { 4. };
        let dh = amount * k * if amount > 0. { 2. } else { 1.5 };
        [x - left - dw * 0.5, y, w + left + right + dw, h + dh]
    }).collect()
}

/// The list with item `id` switched (an id that is not in the list changes nothing).
pub fn toggled(list: &[RestEntry], id: &str) -> Vec<RestEntry> {
    list.iter().map(|e| if e.id == id { RestEntry { on: !e.on, ..e.clone() } } else { e.clone() }).collect()
}

/// The list with item `id` moved by `delta` places (stopped at both ends).
pub fn moved(list: &[RestEntry], id: &str, delta: i32) -> Vec<RestEntry> {
    let mut v = list.to_vec();
    let Some(from) = v.iter().position(|e| e.id == id) else { return v };
    let to = (from as i32 + delta).clamp(0, v.len() as i32 - 1) as usize;
    let e = v.remove(from);
    v.insert(to, e);
    v
}

/// One line of the own text: whitespace and line breaks become one space, at most [`TEXT_MAX`] characters, and a letter is never left
/// without the accent that was typed after it (text typed with combining marks).
pub fn clip_text(s: &str) -> String {
    let line = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars: Vec<char> = line.chars().collect();
    if chars.len() > TEXT_MAX {
        let cut_in_a_mark = ('\u{300}'..='\u{36F}').contains(&chars[TEXT_MAX]);
        chars.truncate(TEXT_MAX);
        if cut_in_a_mark {
            while chars.last().is_some_and(|c| ('\u{300}'..='\u{36F}').contains(c)) {
                chars.pop();
            }
            chars.pop();
        }
    }
    chars.into_iter().collect::<String>().trim_end().to_string()
}

pub(crate) fn countdown_fields(name: &str, date: &str) -> Option<(String, String)> {
    parse_date(date)?;
    Some((clip_text(name), date.trim().to_owned()))
}

/// A day typed as `YYYY-MM-DD` (exactly that, and a real day).
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let mut p = s.trim().split('-');
    let (y, m, d) = (p.next()?, p.next()?, p.next()?);
    if p.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 || !(y.chars().chain(m.chars()).chain(d.chars())).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (y, m, d) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    NaiveDate::from_ymd_opt(y, m, d).map(|_| (y, m, d))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    Left(i64),
    Today,
}

/// Days from `today` to `date`: `None` for a day that does not read or has passed.
pub fn countdown(date: &str, today: (i32, u32, u32)) -> Option<Count> {
    let (y, m, d) = parse_date(date)?;
    let target = NaiveDate::from_ymd_opt(y, m, d)?;
    let now = NaiveDate::from_ymd_opt(today.0, today.1, today.2)?;
    match (target - now).num_days() {
        n if n < 0 => None,
        0 => Some(Count::Today),
        n => Some(Count::Left(n)),
    }
}

/// The battery to show: this PC's, else the lowest Bluetooth device's (with its name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatteryPart {
    pub label: Option<String>,
    pub percent: u8,
    pub charging: bool,
}

pub fn battery_part(pc: &BatterySnapshot, devices: &[(String, u8)]) -> Option<BatteryPart> {
    if pc.present && let Some(percent) = pc.percent {
        return Some(BatteryPart { label: None, percent, charging: pc.charging });
    }
    devices.iter().min_by_key(|(_, p)| *p).map(|(name, p)| BatteryPart { label: Some(name.clone()), percent: *p, charging: false })
}

/// `12/11 ÂL`, a leap month `12/6N ÂL`.
pub fn lunar_label(year: i32, month: u32, day: u32) -> String {
    let x = crate::lunar::from_solar(year, month, day);
    format!("{}/{}{} {}", x.day, x.month, if x.leap { "N" } else { "" }, t!("Lunar"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rf_win::sysstatus::power::from_status;

    fn e(id: &str, on: bool) -> RestEntry {
        RestEntry { id: id.into(), on }
    }

    fn ids(l: &[RestEntry]) -> Vec<&str> {
        l.iter().map(|e| e.id.as_str()).collect()
    }

    #[test]
    fn the_item_ids_are_the_settings_ids() {
        for (i, item) in RestItem::ALL.iter().enumerate() {
            assert_eq!(item.id(), REST_IDS[i]);
            assert_eq!(RestItem::from_id(item.id()), Some(*item));
        }
        assert_eq!(RestItem::from_id("zzz"), None);
    }

    #[test]
    fn visible_keeps_the_order_and_drops_what_has_nothing_to_show() {
        let list = [e("date", true), e("weather", true), e("time", true), e("lunar", false)];
        assert_eq!(visible(&list, |_| true), [RestItem::Date, RestItem::Weather, RestItem::Time]);
        assert_eq!(visible(&list, |i| i != RestItem::Weather), [RestItem::Date, RestItem::Time]);
    }

    #[test]
    fn split_only_populated_groups_and_keep_the_clock_together() {
        use RestItem::*;
        let items = [Weather, Time, Date, Battery].map(|item| (item, String::new()));
        assert_eq!(groups(IdleLayout::Single, &items), [vec![0, 1, 2, 3]]);
        assert_eq!(groups(IdleLayout::Two, &items), [vec![0, 1, 2], vec![3]]);
        assert_eq!(groups(IdleLayout::Three, &items), [vec![0], vec![1, 2], vec![3]]);
        assert_eq!(groups(IdleLayout::Two, &items[..3]), [vec![0], vec![1, 2]]);
        assert_eq!(groups(IdleLayout::Three, &items[1..3]), [vec![0, 1]]);
        let reordered = [Battery, Text, Weather, Lunar, Countdown].map(|item| (item, String::new()));
        assert_eq!(groups(IdleLayout::Three, &reordered), [vec![0], vec![1, 3, 4], vec![2]]);
    }

    #[test]
    fn pill_frames_follow_the_width_without_stretching_the_gaps() {
        for k in [0.8, 0.85, 1., 1.15] {
            for width in [190., 300., MAX_W] {
                let frames = pill_frames([15., 7., width * k, 36. * k], &[80., 120., 64.], 9. * k);
                assert_eq!(frames[0][0], 15.);
                for pair in frames.windows(2) {
                    assert!((pair[1][0] - pair[0][0] - pair[0][2] - 9. * k).abs() < 0.001);
                }
                assert!((frames[2][0] + frames[2][2] - 15. - width * k).abs() < 0.001);
            }
        }
    }

    #[test]
    fn split_opens_progressively_and_hover_only_moves_the_pointed_pill() {
        for sizes in [&[180., 64.][..], &[80., 120., 64.][..]] {
            let base = pill_frames([10., 5., 290., 36.], sizes, 9.);
            let mut last_gap = -37.;
            for step in 0..=10 {
                let frames = split_frames(&base, 9., step as f32 / 10., &[0.; 3], 1.);
                let gap = frames[1][0] - frames[0][0] - frames[0][2];
                assert!(gap > last_gap);
                last_gap = gap;
                assert_eq!(frames[0][0], 10.);
            }
            assert_eq!(split_frames(&base, 9., 1., &[0.; 3], 1.), base);
            for i in 0..base.len() {
                let mut hover = [0.; 3];
                hover[i] = 1.;
                let frames = split_frames(&base, 9., 1., &hover, 1.);
                for j in 0..base.len() {
                    assert_eq!(frames[j] != base[j], i == j);
                }
                assert!(frames[i][3] > base[i][3]);
            }
        }
    }

    #[test]
    fn with_nothing_left_it_is_the_time() {
        assert_eq!(visible(&[e("date", false)], |_| true), [RestItem::Time]);
        assert_eq!(visible(&[e("date", true)], |_| false), [RestItem::Time]);
        assert_eq!(visible(&[], |_| true), [RestItem::Time]);
    }

    #[test]
    fn toggled_and_moved_change_what_they_say() {
        let l = [e("weather", true), e("time", true), e("date", true)];
        assert!(!toggled(&l, "time")[1].on && toggled(&l, "zzz") == l.to_vec());
        assert_eq!(ids(&moved(&l, "weather", 1)), ["time", "weather", "date"]);
        assert_eq!(ids(&moved(&l, "weather", -1)), ["weather", "time", "date"], "stopped at the top");
        assert_eq!(ids(&moved(&l, "date", 1)), ["weather", "time", "date"], "stopped at the bottom");
        assert_eq!(moved(&l, "zzz", 1), l.to_vec());
    }

    #[test]
    fn the_own_line_is_one_short_line() {
        assert_eq!(clip_text("  Khôi  Phạm\nKý "), "Khôi Phạm Ký");
        assert_eq!(clip_text(&"x".repeat(60)).chars().count(), TEXT_MAX);
        assert_eq!(clip_text(""), "");
        let typed_with_marks = "Vie\u{0302}\u{0323}t Nam";
        assert_eq!(clip_text(typed_with_marks), typed_with_marks, "short text is left alone");
        // a mark that would be cut from its letter takes the letter with it
        let edge = format!("{}e\u{0301}x", "a".repeat(39));
        assert_eq!(clip_text(&edge), "a".repeat(39));
        let double = format!("{}e\u{0323}\u{0302}", "a".repeat(38));
        assert_eq!(clip_text(&double), "a".repeat(38));
    }

    #[test]
    fn countdown_saves_both_fields_only_after_a_valid_date() {
        let name = "  My  event ";
        assert_eq!(countdown_fields(name, ""), None);
        assert_eq!(countdown_fields(name, "2027-02-29"), None);
        assert_eq!(countdown_fields(name, " 2028-02-29 "), Some(("My event".into(), "2028-02-29".into())));
    }

    #[test]
    fn countdown_reads_only_real_future_days() {
        let today = (2026, 12, 31);
        assert_eq!(countdown("2027-01-01", today), Some(Count::Left(1)));
        assert_eq!(countdown("2027-01-02", today), Some(Count::Left(2)), "across the year");
        assert_eq!(countdown("2026-12-31", today), Some(Count::Today));
        assert_eq!(countdown("2026-12-30", today), None);
        for bad in ["2026-02-30", "abc", "", "2027-2-3", "2027-01-01-05", "27-01-01"] {
            assert_eq!(countdown(bad, today), None, "{bad}");
        }
        assert_eq!(countdown("2028-02-29", (2028, 2, 28)), Some(Count::Left(1)), "a leap day");
        assert_eq!(parse_date(" 2027-01-01 "), Some((2027, 1, 1)));
    }

    #[test]
    fn the_battery_is_this_pcs_or_the_lowest_device() {
        let laptop = from_status(1, 8, 80, 0, u32::MAX);
        let none = from_status(0, 128, 0, 0, 0);
        let devices = vec![("Mouse".to_string(), 60), ("Buds".to_string(), 35)];
        assert_eq!(battery_part(&laptop, &devices), Some(BatteryPart { label: None, percent: 80, charging: true }));
        assert_eq!(battery_part(&none, &devices), Some(BatteryPart { label: Some("Buds".into()), percent: 35, charging: false }));
        assert_eq!(battery_part(&none, &[]), None);
    }

    #[test]
    fn the_lunar_label_is_day_slash_month() {
        assert!(lunar_label(2026, 12, 20).starts_with("12/11 "));
        assert!(lunar_label(2025, 8, 1).starts_with("8/6N "), "a leap month");
    }
}
