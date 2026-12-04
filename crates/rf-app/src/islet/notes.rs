//! Quick notes on the island: plain texts, the latest changed first, kept in `islet-notes.json` beside the settings. Pure and tested;
//! the island lists them on the clock card's Notes tab and edits one in place.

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
        self.title.trim().is_empty() && self.text.trim().is_empty() && self.checklist.iter().all(|c| c.text.trim().is_empty())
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
        self.notes.insert(0, Note { id, title: String::new(), text: String::new(), checklist: Vec::new(), changed_ms: now_ms });
        self.notes.truncate(MAX_NOTES);
        id
    }

    /// Writes a note's text; a note left empty is removed. Returns whether anything changed.
    pub fn set(&mut self, id: u64, text: &str, now_ms: i64) -> bool {
        let text: String = text.chars().take(MAX_LEN).collect();
        let Some(i) = self.notes.iter().position(|n| n.id == id) else { return false };
        if text.trim().is_empty() && self.notes[i].title.trim().is_empty() && self.notes[i].checklist.is_empty() {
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

    /// Writes a whole note (the note window: title, text, checklist; things to do left blank go). A note left empty is removed; one
    /// not there (removed meanwhile) is added again. Returns whether anything changed.
    pub fn set_all(&mut self, id: u64, title: &str, text: &str, checklist: &[Check], now_ms: i64) -> bool {
        let n = Note {
            id,
            title: title.trim().chars().take(200).collect(),
            text: text.chars().take(MAX_LEN).collect(),
            checklist: checklist.iter().filter(|c| !c.text.trim().is_empty()).take(MAX_CHECKS).map(|c| Check { text: c.text.trim().chars().take(500).collect(), done: c.done }).collect(),
            changed_ms: now_ms,
        };
        let at = self.notes.iter().position(|x| x.id == id);
        if n.is_empty() {
            return at.map(|i| self.notes.remove(i)).is_some();
        }
        if let Some(i) = at {
            let old = &self.notes[i];
            if old.title == n.title && old.text == n.text && old.checklist == n.checklist {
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

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.notes.len();
        self.notes.retain(|n| n.id != id);
        before != self.notes.len()
    }
}

pub fn file() -> Option<PathBuf> {
    crate::settings::app_dir().map(|d| d.join("islet-notes.json"))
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
        assert!(b.set_all(id, " Shopping ", "", &list, 3));
        let n = b.get(id).unwrap();
        assert_eq!((n.title.as_str(), n.checklist.len()), ("Shopping", 2));
        assert_eq!(n.title(20).as_deref(), Some("Shopping"));
        assert_eq!(n.rest(40), "☑ 1/2");
        assert!(!b.set_all(id, "Shopping", "", &list, 4), "nothing changed");
        assert!(b.toggle_check(id, 1));
        assert_eq!(b.get(id).unwrap().rest(40), "☑ 2/2");
        // the island's plain editor keeps the title and the list
        assert!(!b.set(id, "", 5), "the text was empty already");
        assert!(b.get(id).is_some());
        let back = Notebook::from_json(&b.to_json());
        assert_eq!(back.notes, b.notes);
        assert!(b.set_all(id, "", " ", &[], 6) && b.get(id).is_none(), "an empty note goes");
        assert!(b.set_all(77, "Back", "", &[], 7) && b.get(77).is_some(), "a note removed meanwhile comes back");
    }
}
