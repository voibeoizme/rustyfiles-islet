//! The clipboard's history on the island (Islet's `ClipboardHistory`), pure and tested: texts, files and pictures copied, newest
//! first, the pinned ones on top. At most 40 that are not pinned (8 of them pictures) and 20 pinned. Only the PINNED texts and files
//! are written to disk (`islet-clips.json` beside the settings), the rest lives in memory while the island runs; pictures are never
//! written. What a program marks as private (a password manager's copy) never comes here (`rf_win::clipboard::is_private`).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const MAX_RECENT: usize = 40;
pub const MAX_PICTURES: usize = 8;
pub const MAX_PINNED: usize = 20;
/// Quick paste lists the pinned texts and this many recent ones.
pub const QUICK_RECENT: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Content {
    Text(String),
    Files(Vec<PathBuf>),
    /// A picture: its key in the island's picture cache (the bytes stay there) and its size in pixels when known.
    Picture { key: u64, w: u32, h: u32 },
}

impl Content {
    /// What makes two copies the same one.
    fn same(&self, other: &Content) -> bool {
        match (self, other) {
            (Content::Picture { key: a, .. }, Content::Picture { key: b, .. }) => a == b,
            (a, b) => a == b,
        }
    }

    pub fn is_picture(&self) -> bool {
        matches!(self, Content::Picture { .. })
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Content::Text(t) => Some(t),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub id: u64,
    pub content: Content,
    /// When it was copied (ms since 1970).
    pub at_ms: i64,
    pub pinned: bool,
    /// Its folder (`folders.rs`; only a pinned one is in one).
    pub folder: Option<u64>,
}

#[derive(Default)]
pub struct History {
    items: Vec<Clip>,
    next: u64,
}

impl History {
    /// Pinned first (in the order they were pinned or copied), then the others, newest first.
    pub fn items(&self) -> Vec<&Clip> {
        self.items.iter().filter(|c| c.pinned).chain(self.items.iter().filter(|c| !c.pinned)).collect()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn find(&self, id: u64) -> Option<&Clip> {
        self.items.iter().find(|c| c.id == id)
    }

    /// A new copy (an empty or blank text is not one). A copy already there moves to the top and keeps its pin. Returns the picture
    /// keys that fell out (their bytes can go).
    pub fn add(&mut self, content: Content, at_ms: i64) -> Vec<u64> {
        if let Content::Text(t) = &content
            && t.trim().is_empty()
        {
            return Vec::new();
        }
        if let Content::Files(f) = &content
            && f.is_empty()
        {
            return Vec::new();
        }
        let (mut pinned, mut folder) = (false, None);
        let id = match self.items.iter().position(|c| c.content.same(&content)) {
            Some(i) => {
                let old = self.items.remove(i);
                pinned = old.pinned;
                folder = old.folder;
                old.id
            }
            None => {
                self.next += 1;
                self.next
            }
        };
        self.items.insert(0, Clip { id, content, at_ms, pinned, folder });
        self.trim()
    }

    /// Pins or unpins; false when 20 are pinned already (or it is a picture, which is never kept).
    pub fn toggle_pin(&mut self, id: u64) -> bool {
        let pinned = self.items.iter().filter(|c| c.pinned).count();
        let Some(c) = self.items.iter_mut().find(|c| c.id == id) else { return false };
        if !c.pinned && (pinned >= MAX_PINNED || c.content.is_picture()) {
            return false;
        }
        c.pinned = !c.pinned;
        if !c.pinned {
            c.folder = None;
        }
        true
    }

    /// Puts a clip in a folder (`None`: out of it). One put in a folder is pinned (kept); false when it cannot be (a picture, or 20
    /// pinned already).
    pub fn move_to(&mut self, id: u64, folder: Option<u64>) -> bool {
        let pinned = self.items.iter().filter(|c| c.pinned).count();
        let Some(c) = self.items.iter_mut().find(|c| c.id == id) else { return false };
        if folder.is_some() && !c.pinned {
            if pinned >= MAX_PINNED || c.content.is_picture() {
                return false;
            }
            c.pinned = true;
        }
        c.folder = folder;
        true
    }

    /// A folder went: its clips stay pinned, in none.
    pub fn forget_folder(&mut self, folder: u64) {
        for c in self.items.iter_mut().filter(|c| c.folder == Some(folder)) {
            c.folder = None;
        }
    }

    /// Removes one; returns its picture key when it was a picture.
    pub fn remove(&mut self, id: u64) -> Option<u64> {
        let i = self.items.iter().position(|c| c.id == id)?;
        match self.items.remove(i).content {
            Content::Picture { key, .. } => Some(key),
            _ => None,
        }
    }

    /// Clears what is not pinned; returns the picture keys that went.
    pub fn clear_unpinned(&mut self) -> Vec<u64> {
        let gone = self.items.iter().filter(|c| !c.pinned).filter_map(|c| if let Content::Picture { key, .. } = c.content { Some(key) } else { None }).collect();
        self.items.retain(|c| c.pinned);
        gone
    }

    fn trim(&mut self) -> Vec<u64> {
        let (mut recent, mut pictures) = (0, 0);
        let mut gone = Vec::new();
        self.items.retain(|c| {
            if c.pinned {
                return true;
            }
            recent += 1;
            if c.content.is_picture() {
                pictures += 1;
            }
            let keep = recent <= MAX_RECENT && (!c.content.is_picture() || pictures <= MAX_PICTURES);
            if !keep {
                if let Content::Picture { key, .. } = c.content {
                    gone.push(key);
                }
                recent -= 1;
                if c.content.is_picture() {
                    pictures -= 1;
                }
            }
            keep
        });
        gone
    }

    /// Quick paste's list: the pinned texts, then the 10 latest texts.
    pub fn quick(&self) -> Vec<&Clip> {
        let texts: Vec<&Clip> = self.items().into_iter().filter(|c| c.content.text().is_some_and(|t| !t.trim().is_empty())).collect();
        texts.iter().filter(|c| c.pinned).chain(texts.iter().filter(|c| !c.pinned).take(QUICK_RECENT)).copied().collect()
    }

    // ---- the pinned ones on disk

    pub fn pinned_json(&self) -> String {
        let kept: Vec<Saved> = self.items.iter().filter(|c| c.pinned && !c.content.is_picture()).map(|c| Saved { content: c.content.clone(), at_ms: c.at_ms, folder: c.folder }).collect();
        serde_json::to_string_pretty(&kept).unwrap_or_else(|_| "[]".into())
    }

    /// Puts back the pinned ones read from disk (under what is there now).
    pub fn restore(&mut self, json: &str) {
        let Ok(saved) = serde_json::from_str::<Vec<Saved>>(json) else { return };
        for s in saved.into_iter().take(MAX_PINNED) {
            if s.content.is_picture() || self.items.iter().any(|c| c.content.same(&s.content)) {
                continue;
            }
            self.next += 1;
            self.items.push(Clip { id: self.next, content: s.content, at_ms: s.at_ms, pinned: true, folder: s.folder });
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    content: Content,
    at_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<u64>,
}

/// A text in one line for a row: blanks folded, cut at `max` characters.
pub fn one_line(text: &str, max: usize) -> String {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if folded.chars().count() > max { format!("{}…", folded.chars().take(max).collect::<String>()) } else { folded }
}

/// Where the pinned ones are kept.
pub fn file() -> Option<PathBuf> {
    crate::settings::app_dir().map(|d| d.join("islet-clips.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_put_in_a_folder_is_kept_with_it() {
        let mut h = History::default();
        h.add(Content::Text("a".into()), 1);
        let id = h.items()[0].id;
        assert!(h.move_to(id, Some(2)));
        assert!(h.find(id).unwrap().pinned);
        let mut back = History::default();
        back.restore(&h.pinned_json());
        assert_eq!(back.items()[0].folder, Some(2));
        h.forget_folder(2);
        assert_eq!(h.find(id).unwrap().folder, None);
        assert!(h.find(id).unwrap().pinned);
        assert!(h.move_to(id, Some(3)) && h.toggle_pin(id));
        assert_eq!(h.find(id).unwrap().folder, None, "unpinned is out of its folder");
    }

    fn t(s: &str) -> Content {
        Content::Text(s.into())
    }

    #[test]
    fn a_copy_again_moves_up_and_keeps_its_pin() {
        let mut h = History::default();
        h.add(t("a"), 1);
        h.add(t("b"), 2);
        let a = h.items()[1].id;
        assert!(h.toggle_pin(a));
        h.add(t("c"), 3);
        h.add(t("a"), 4);
        let items = h.items();
        assert_eq!(items[0].content, t("a"));
        assert!(items[0].pinned && items[0].id == a);
        assert_eq!(items[1].content, t("c"));
        h.add(t("   "), 5);
        assert_eq!(h.len(), 3);
    }

    #[test]
    fn the_history_keeps_40_and_8_pictures() {
        let mut h = History::default();
        let mut gone = Vec::new();
        for i in 0..12u64 {
            gone.extend(h.add(Content::Picture { key: i, w: 1, h: 1 }, i as i64));
        }
        assert_eq!(gone, vec![0, 1, 2, 3]);
        for i in 0..50 {
            h.add(t(&format!("t{i}")), 100 + i);
        }
        assert_eq!(h.len(), MAX_RECENT);
        assert!(h.items().iter().all(|c| !c.content.is_picture()));
    }

    #[test]
    fn pins_are_limited_and_pictures_are_never_pinned() {
        let mut h = History::default();
        for i in 0..25 {
            h.add(t(&format!("{i}")), i);
        }
        let ids: Vec<u64> = h.items().iter().map(|c| c.id).collect();
        let ok = ids.iter().filter(|&&id| h.toggle_pin(id)).count();
        assert_eq!(ok, MAX_PINNED);
        h.add(Content::Picture { key: 9, w: 1, h: 1 }, 99);
        let pic = h.items().iter().find(|c| c.content.is_picture()).unwrap().id;
        assert!(!h.toggle_pin(pic));
        assert_eq!(h.clear_unpinned(), vec![9]);
        assert_eq!(h.len(), MAX_PINNED);
    }

    #[test]
    fn quick_paste_lists_pinned_then_ten_texts() {
        let mut h = History::default();
        for i in 0..15 {
            h.add(t(&format!("{i}")), i);
        }
        h.add(Content::Files(vec!["C:\\a".into()]), 20);
        let first = h.items().iter().find(|c| c.content == t("0")).unwrap().id;
        h.toggle_pin(first);
        let q = h.quick();
        assert_eq!(q.len(), 11);
        assert_eq!(q[0].content, t("0"));
        assert_eq!(q[1].content, t("14"));
    }

    #[test]
    fn pinned_ones_go_to_disk_and_back() {
        let mut h = History::default();
        h.add(t("keep"), 1);
        h.add(Content::Files(vec!["C:\\x.txt".into()]), 2);
        h.add(t("drop"), 3);
        for c in h.items().iter().map(|c| (c.id, c.content.clone())).collect::<Vec<_>>() {
            if c.1 != t("drop") {
                h.toggle_pin(c.0);
            }
        }
        let json = h.pinned_json();
        let mut back = History::default();
        back.restore(&json);
        assert_eq!(back.len(), 2);
        assert!(back.items().iter().all(|c| c.pinned));
        back.restore("not json");
        assert_eq!(back.len(), 2);
        assert_eq!(one_line("a\n  b\tc", 10), "a b c");
        assert_eq!(one_line("abcdef", 3), "abc…");
    }
}
