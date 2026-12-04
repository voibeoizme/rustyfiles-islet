//! Quick notes on the island: plain texts, the latest changed first, kept in `islet-notes.json` beside the settings. Pure and tested;
//! the island lists them on the clock card's Notes tab and edits one in place.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// At most this many notes (the oldest go past it).
pub const MAX_NOTES: usize = 200;
/// A note's length at most (characters).
pub const MAX_LEN: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    pub text: String,
    /// Last changed (ms since 1970).
    pub changed_ms: i64,
}

impl Note {
    /// Its first line with words in it (cut), or `None` for an empty note.
    pub fn title(&self, max: usize) -> Option<String> {
        self.text.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| cut(l, max))
    }

    /// The words after the title, in one line.
    pub fn rest(&self, max: usize) -> String {
        let mut lines = self.text.lines().map(str::trim).filter(|l| !l.is_empty());
        lines.next();
        cut(&lines.collect::<Vec<_>>().join(" "), max)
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
        self.notes.insert(0, Note { id, text: String::new(), changed_ms: now_ms });
        self.notes.truncate(MAX_NOTES);
        id
    }

    /// Writes a note's text; a note left empty is removed. Returns whether anything changed.
    pub fn set(&mut self, id: u64, text: &str, now_ms: i64) -> bool {
        let text: String = text.chars().take(MAX_LEN).collect();
        let Some(i) = self.notes.iter().position(|n| n.id == id) else { return false };
        if text.trim().is_empty() {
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
}
