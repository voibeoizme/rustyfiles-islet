//! Quick notes on the island: plain texts, the latest changed first, kept in `islet-notes.json` beside the settings. Pure and tested;
//! the island lists them on the clock card's Notes tab and edits one in place; the note window gives one a title, things to do, a
//! folder (`folders.rs`, shared with the clipboard), a reminder (once or every day), pictures and formatting (Markdown marks: `**`,
//! `_`, `~~`, `## `, `- `, shown formatted in the window's preview).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// At most this many notes (the oldest go past it).
pub const MAX_NOTES: usize = 200;
/// A note's length at most (characters).
pub const MAX_LEN: usize = 20_000;

/// One thing to do in a note (Islet's checklist).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub text: String,
    pub done: bool,
}

/// A checklist of at most this many things.
pub const MAX_CHECKS: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    /// Its own title (Islet's); empty: the first line of the text is shown as the title (the notes written on the island).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checklist: Vec<Check>,
    /// Last changed (ms since 1970).
    pub changed_ms: i64,
    /// Its folder (`folders.rs`); `None`: none ("General").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind: Option<Remind>,
    /// Its pictures: file names in its own folder beside the notes (`images_dir`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
}

/// A note's reminder: when it rings next (ms since 1970), and for one that rings every day its time of day (local hour, minute).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remind {
    pub at_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily: Option<(u8, u8)>,
}

/// A rung reminder put off by "Snooze" (ms).
pub const SNOOZE_MS: i64 = 10 * 60_000;
/// At most this many pictures in a note.
pub const MAX_IMAGES: usize = 12;

/// What the note window writes (`Notebook::set_all`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub text: String,
    pub checklist: Vec<Check>,
    pub folder: Option<u64>,
    pub remind: Option<Remind>,
    pub images: Vec<String>,
}

impl Note {
    /// Its title, or its first line with words in it (cut), or `None` for an empty note.
    pub fn title(&self, max: usize) -> Option<String> {
        let t = self.title.trim();
        if !t.is_empty() {
            return Some(cut(t, max));
        }
        self.text.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| cut(l, max))
    }

    /// The words after the title, in one line (with how many things are done when it has a checklist).
    pub fn rest(&self, max: usize) -> String {
        let mut lines = self.text.lines().map(str::trim).filter(|l| !l.is_empty());
        if self.title.trim().is_empty() {
            lines.next();
        }
        let words = lines.collect::<Vec<_>>().join(" ");
        if self.checklist.is_empty() {
            return cut(&words, max);
        }
        let done = self.checklist.iter().filter(|c| c.done).count();
        let count = format!("☑ {done}/{}", self.checklist.len());
        if words.is_empty() { count } else { cut(&format!("{count} · {words}"), max) }
    }

    fn is_empty(&self) -> bool {
        self.title.trim().is_empty() && self.text.trim().is_empty() && self.checklist.iter().all(|c| c.text.trim().is_empty()) && self.images.is_empty()
    }

    /// A new empty note.
    pub fn blank(id: u64, now_ms: i64) -> Note {
        Note { id, title: String::new(), text: String::new(), checklist: Vec::new(), changed_ms: now_ms, folder: None, remind: None, images: Vec::new() }
    }
}

fn cut(s: &str, max: usize) -> String {
    if s.chars().count() > max { format!("{}…", s.chars().take(max).collect::<String>()) } else { s.to_string() }
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Notebook {
    pub notes: Vec<Note>,
}

impl Notebook {
    pub fn from_json(json: &str) -> Notebook {
        let mut b: Notebook = serde_json::from_str(json).unwrap_or_default();
        b.notes.sort_by(|a, b| b.changed_ms.cmp(&a.changed_ms));
        b
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{\"notes\":[]}".into())
    }

    pub fn get(&self, id: u64) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }

    /// A new empty note on top; its id.
    pub fn add(&mut self, now_ms: i64) -> u64 {
        let id = self.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        self.notes.insert(0, Note::blank(id, now_ms));
        self.notes.truncate(MAX_NOTES);
        id
    }

    /// Writes a note's text; a note left empty is removed. Returns whether anything changed.
    pub fn set(&mut self, id: u64, text: &str, now_ms: i64) -> bool {
        let text: String = text.chars().take(MAX_LEN).collect();
        let Some(i) = self.notes.iter().position(|n| n.id == id) else { return false };
        if text.trim().is_empty() && self.notes[i].title.trim().is_empty() && self.notes[i].checklist.is_empty() && self.notes[i].images.is_empty() {
            self.notes.remove(i);
            return true;
        }
        if self.notes[i].text == text {
            return false;
        }
        let mut n = self.notes.remove(i);
        n.text = text;
        n.changed_ms = now_ms;
        self.notes.insert(0, n);
        true
    }

    /// Writes a whole note (the note window: title, text, checklist, folder, reminder, pictures; things to do left blank go). A note
    /// left empty is removed; one not there (removed meanwhile) is added again. Returns whether anything changed.
    pub fn set_all(&mut self, id: u64, d: &Draft, now_ms: i64) -> bool {
        let n = Note {
            id,
            title: d.title.trim().chars().take(200).collect(),
            text: d.text.chars().take(MAX_LEN).collect(),
            checklist: d.checklist.iter().filter(|c| !c.text.trim().is_empty()).take(MAX_CHECKS).map(|c| Check { text: c.text.trim().chars().take(500).collect(), done: c.done }).collect(),
            changed_ms: now_ms,
            folder: d.folder,
            remind: d.remind,
            images: d.images.iter().take(MAX_IMAGES).cloned().collect(),
        };
        let at = self.notes.iter().position(|x| x.id == id);
        if n.is_empty() {
            return at.map(|i| self.notes.remove(i)).is_some();
        }
        if let Some(i) = at {
            let old = &self.notes[i];
            if old.title == n.title && old.text == n.text && old.checklist == n.checklist && old.folder == n.folder && old.remind == n.remind && old.images == n.images {
                return false;
            }
            self.notes.remove(i);
        }
        self.notes.insert(0, n);
        self.notes.truncate(MAX_NOTES);
        true
    }

    /// Ticks or unticks one thing to do.
    #[cfg(test)]
    pub fn toggle_check(&mut self, id: u64, index: usize) -> bool {
        let Some(c) = self.notes.iter_mut().find(|n| n.id == id).and_then(|n| n.checklist.get_mut(index)) else { return false };
        c.done = !c.done;
        true
    }

    /// The note whose reminder is due at `now_ms` (the earliest).
    pub fn due(&self, now_ms: i64) -> Option<u64> {
        self.notes.iter().filter_map(|n| n.remind.filter(|r| r.at_ms <= now_ms).map(|r| (r.at_ms, n.id))).min().map(|(_, id)| id)
    }

    /// A rung reminder is put off ten minutes.
    pub fn snooze(&mut self, id: u64, now_ms: i64) -> bool {
        let Some(r) = self.notes.iter_mut().find(|n| n.id == id).and_then(|n| n.remind.as_mut()) else { return false };
        r.at_ms = now_ms + SNOOZE_MS;
        true
    }

    /// A rung reminder is done: one of every day goes to `next_daily_ms` (the next time of day, worked out by the caller in local
    /// time), one that rang once goes.
    pub fn reminder_done(&mut self, id: u64, next_daily_ms: impl Fn(u8, u8) -> i64) -> bool {
        let Some(n) = self.notes.iter_mut().find(|n| n.id == id) else { return false };
        n.remind = match n.remind {
            Some(Remind { daily: Some((h, m)), .. }) => Some(Remind { at_ms: next_daily_ms(h, m), daily: Some((h, m)) }),
            _ => None,
        };
        true
    }

    /// The notes in a folder (`None`: all), newest first.
    pub fn in_folder(&self, folder: Option<u64>) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(move |n| folder.is_none() || n.folder == folder)
    }

    /// A folder went: its notes go to none.
    pub fn forget_folder(&mut self, folder: u64) -> bool {
        let mut changed = false;
        for n in self.notes.iter_mut().filter(|n| n.folder == Some(folder)) {
            n.folder = None;
            changed = true;
        }
        changed
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.notes.len();
        self.notes.retain(|n| n.id != id);
        before != self.notes.len()
    }
}

pub fn file() -> Option<PathBuf> {
    crate::settings::app_dir().map(|d| d.join("islet-notes.json"))
}

/// Where a note's pictures are kept (`islet-notes/<id>/`).
pub fn images_dir(id: u64) -> Option<PathBuf> {
    crate::settings::app_dir().map(|d| d.join("islet-notes").join(id.to_string()))
}

/// The next time of day `hour:minute` after `now` (local time): today when it is still to come, else tomorrow.
pub fn next_daily(now: chrono::NaiveDateTime, hour: u8, minute: u8) -> chrono::NaiveDateTime {
    let t = chrono::NaiveTime::from_hms_opt(u32::from(hour % 24), u32::from(minute % 60), 0).unwrap_or_default();
    let today = now.date().and_time(t);
    if today > now { today } else { today + chrono::Duration::days(1) }
}

/// A Markdown mark around the selected text (`**`, `_`, `~~`), or taken off when it is there already. Returns the new text of the
/// selection.
pub fn toggle_mark(selected: &str, mark: &str) -> String {
    let m = mark.len();
    if selected.len() >= 2 * m && selected.starts_with(mark) && selected.ends_with(mark) {
        selected[m..selected.len() - m].to_string()
    } else {
        format!("{mark}{selected}{mark}")
    }
}

/// A Markdown line start (`## ` a heading, `- ` a list) on each line of the selected text, or taken off when every line has it.
pub fn toggle_prefix(selected: &str, prefix: &str) -> String {
    let lines: Vec<&str> = selected.split('\n').collect();
    let all = lines.iter().all(|l| l.starts_with(prefix));
    lines.iter().map(|l| if all { l[prefix.len()..].to_string() } else { format!("{prefix}{l}") }).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_written_newest_first_and_empty_ones_go() {
        let mut b = Notebook::default();
        let a = b.add(1);
        let c = b.add(2);
        assert!(b.set(a, "Shopping\nmilk\n\neggs", 3));
        assert_eq!(b.notes[0].id, a);
        assert_eq!(b.notes[0].title(20).as_deref(), Some("Shopping"));
        assert_eq!(b.notes[0].rest(20), "milk eggs");
        assert!(!b.set(a, "Shopping\nmilk\n\neggs", 4));
        assert!(b.set(c, "  \n ", 5));
        assert!(b.get(c).is_none());
        let back = Notebook::from_json(&b.to_json());
        assert_eq!(back.notes, b.notes);
        assert!(Notebook::from_json("junk").notes.is_empty());
        assert!(b.remove(a) && !b.remove(a));
    }

    #[test]
    fn ids_never_repeat_and_titles_are_cut() {
        let mut b = Notebook::default();
        let a = b.add(0);
        b.set(a, &"x".repeat(50), 1);
        let n = b.add(2);
        assert_ne!(a, n);
        assert_eq!(b.get(a).unwrap().title(10).unwrap().chars().count(), 11);
        assert_eq!(b.get(n).unwrap().title(10), None);
    }

    #[test]
    fn a_note_from_the_window_has_a_title_and_things_to_do() {
        let mut b = Notebook::from_json(r#"{"notes":[{"id":4,"text":"old\nnote","changed_ms":1}]}"#);
        assert_eq!(b.get(4).unwrap().title(20).as_deref(), Some("old"), "notes of 0.6.0 read as they were");
        let id = b.add(2);
        let list = [Check { text: " milk ".into(), done: true }, Check { text: "  ".into(), done: false }, Check { text: "eggs".into(), done: false }];
        let d = |title: &str, text: &str, checklist: &[Check]| Draft { title: title.into(), text: text.into(), checklist: checklist.to_vec(), ..Draft::default() };
        assert!(b.set_all(id, &d(" Shopping ", "", &list), 3));
        let n = b.get(id).unwrap();
        assert_eq!((n.title.as_str(), n.checklist.len()), ("Shopping", 2));
        assert_eq!(n.title(20).as_deref(), Some("Shopping"));
        assert_eq!(n.rest(40), "☑ 1/2");
        assert!(!b.set_all(id, &d("Shopping", "", &list), 4), "nothing changed");
        assert!(b.toggle_check(id, 1));
        assert_eq!(b.get(id).unwrap().rest(40), "☑ 2/2");
        // the island's plain editor keeps the title and the list
        assert!(!b.set(id, "", 5), "the text was empty already");
        assert!(b.get(id).is_some());
        let back = Notebook::from_json(&b.to_json());
        assert_eq!(back.notes, b.notes);
        assert!(b.set_all(id, &d("", " ", &[]), 6) && b.get(id).is_none(), "an empty note goes");
        assert!(b.set_all(77, &d("Back", "", &[]), 7) && b.get(77).is_some(), "a note removed meanwhile comes back");
    }

    #[test]
    fn reminders_ring_snooze_and_come_back_every_day() {
        let mut b = Notebook::default();
        let once = b.add(0);
        let daily = b.add(0);
        let r = |at_ms, daily| Draft { title: "x".into(), remind: Some(Remind { at_ms, daily }), ..Draft::default() };
        b.set_all(once, &r(1000, None), 1);
        b.set_all(daily, &r(500, Some((7, 30))), 1);
        assert_eq!(b.due(400), None);
        assert_eq!(b.due(2000), Some(daily), "the earliest first");
        assert!(b.snooze(daily, 2000));
        assert_eq!(b.get(daily).unwrap().remind.unwrap().at_ms, 2000 + SNOOZE_MS);
        assert_eq!(b.due(2000), Some(once));
        assert!(b.reminder_done(once, |_, _| 0));
        assert_eq!(b.get(once).unwrap().remind, None);
        assert!(b.reminder_done(daily, |h, m| i64::from(h) * 100 + i64::from(m)));
        assert_eq!(b.get(daily).unwrap().remind, Some(Remind { at_ms: 730, daily: Some((7, 30)) }));
        let back = Notebook::from_json(&b.to_json());
        assert_eq!(back.notes, b.notes);
    }

    #[test]
    fn a_daily_time_is_today_when_still_to_come_else_tomorrow() {
        let at = |d: u32, h: u32, m: u32| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, 0).unwrap();
        assert_eq!(next_daily(at(5, 6, 0), 7, 30), at(5, 7, 30));
        assert_eq!(next_daily(at(5, 7, 30), 7, 30), at(6, 7, 30));
        assert_eq!(next_daily(at(5, 23, 0), 7, 30), at(6, 7, 30));
    }

    #[test]
    fn folders_hold_notes_and_a_folder_that_goes_leaves_them_in_none() {
        let mut b = Notebook::default();
        let a = b.add(0);
        let c = b.add(0);
        b.set_all(a, &Draft { title: "a".into(), folder: Some(3), ..Draft::default() }, 1);
        b.set_all(c, &Draft { title: "c".into(), ..Draft::default() }, 2);
        assert_eq!(b.in_folder(Some(3)).count(), 1);
        assert_eq!(b.in_folder(None).count(), 2);
        assert!(b.forget_folder(3));
        assert_eq!(b.in_folder(Some(3)).count(), 0);
    }

    #[test]
    fn marks_go_round_the_selection_and_come_off_again() {
        assert_eq!(toggle_mark("word", "**"), "**word**");
        assert_eq!(toggle_mark("**word**", "**"), "word");
        assert_eq!(toggle_mark("", "_"), "__");
        assert_eq!(toggle_prefix("milk\neggs", "- "), "- milk\n- eggs");
        assert_eq!(toggle_prefix("- milk\n- eggs", "- "), "milk\neggs");
        assert_eq!(toggle_prefix("Title", "## "), "## Title");
    }
}
