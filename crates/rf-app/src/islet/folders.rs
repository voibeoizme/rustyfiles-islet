//! The folders the notes and the pinned clips are put in (Islet's folders, one list for both), kept in `islet-folders.json` beside
//! the settings. Pure and tested; made, chosen and removed in the note window, chosen on the island's Clipboard tab.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// At most this many folders.
pub const MAX_FOLDERS: usize = 12;
/// A folder's name at most (characters).
pub const MAX_NAME: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folders {
    pub list: Vec<Folder>,
}

impl Folders {
    pub fn from_json(json: &str) -> Folders {
        let mut f: Folders = serde_json::from_str(json).unwrap_or_default();
        f.list.truncate(MAX_FOLDERS);
        f
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{\"list\":[]}".into())
    }

    /// A new folder (a blank name is not one; a name already there is that folder); its id.
    pub fn add(&mut self, name: &str) -> Option<u64> {
        let name: String = name.trim().chars().take(MAX_NAME).collect();
        if name.is_empty() {
            return None;
        }
        if let Some(f) = self.list.iter().find(|f| f.name.eq_ignore_ascii_case(&name)) {
            return Some(f.id);
        }
        if self.list.len() >= MAX_FOLDERS {
            return None;
        }
        let id = self.list.iter().map(|f| f.id).max().unwrap_or(0) + 1;
        self.list.push(Folder { id, name });
        Some(id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.list.len();
        self.list.retain(|f| f.id != id);
        before != self.list.len()
    }

    pub fn name(&self, id: u64) -> Option<&str> {
        self.list.iter().find(|f| f.id == id).map(|f| f.name.as_str())
    }

    /// The folder after `now` in the list (`None` after the last): a click on a clip's folder button walks them.
    pub fn next_after(&self, now: Option<u64>) -> Option<u64> {
        match now {
            None => self.list.first().map(|f| f.id),
            Some(id) => {
                let i = self.list.iter().position(|f| f.id == id)?;
                self.list.get(i + 1).map(|f| f.id)
            }
        }
    }
}

pub fn file() -> Option<PathBuf> {
    crate::settings::app_dir().map(|d| d.join("islet-folders.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_made_once_and_walked_in_order() {
        let mut f = Folders::default();
        let work = f.add(" Work ").unwrap();
        let home = f.add("Home").unwrap();
        assert_eq!(f.add("work"), Some(work), "the same name is the same folder");
        assert_eq!(f.add("  "), None);
        assert_eq!(f.name(work), Some("Work"));
        assert_eq!(f.next_after(None), Some(work));
        assert_eq!(f.next_after(Some(work)), Some(home));
        assert_eq!(f.next_after(Some(home)), None);
        assert!(f.remove(work) && !f.remove(work));
        assert_eq!(Folders::from_json(&f.to_json()), f);
        assert!(Folders::from_json("junk").list.is_empty());
        let next = f.add("Again").unwrap();
        assert_ne!(next, work - 1);
    }
}
