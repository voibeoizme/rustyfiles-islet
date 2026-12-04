//! Sending and receiving files on the island (Islet's LAN sharing, `rf_isletlan`): what a send and an offer that came in are at, and the
//! texts they show. Pure and tested; the island (`island.rs`) drives them and `views.rs` draws them.
//!
//! SENDING: files dragged onto the island make it a drop target; let go, it lists the devices on the network (Islet open on a PC or a
//! phone, on the same Wi-Fi) and a click on one sends them, with the progress on the island. Folders are not sent (Islet sends files).
//! RECEIVING (Settings › Islet › Receive files on the network): an offer shows who sends what, and waits for Accept or Decline (2
//! minutes; a text 10); accepted files go to Downloads, and the island tells when they are there (with a button that shows them). A
//! text that is accepted is copied.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use rf_isletlan::{Offer, SendResult};

/// A send from the island: the files dropped, then the device chosen, the bytes sent and how it ended.
pub struct Outgoing {
    /// Empty while files are dragged over the island (not dropped yet).
    pub files: Vec<PathBuf>,
    pub total: u64,
    /// Something dropped that cannot be sent (only folders).
    pub only_folders: bool,
    /// The device chosen (its name), once one is.
    pub to: Option<String>,
    pub done: u64,
    pub result: Option<SendResult>,
    /// When the result came (`backdrop::now_ms`).
    pub ended_at: u64,
    pub cancel: Arc<AtomicBool>,
}

impl Outgoing {
    pub fn dragging() -> Outgoing {
        Outgoing { files: Vec::new(), total: 0, only_folders: false, to: None, done: 0, result: None, ended_at: 0, cancel: Arc::new(AtomicBool::new(false)) }
    }

    /// The files of a drop (folders left out) and their size.
    pub fn dropped(paths: &[PathBuf]) -> Outgoing {
        let mut files = Vec::new();
        let mut total = 0;
        for p in paths {
            if let Ok(m) = std::fs::metadata(p)
                && m.is_file()
            {
                total += m.len();
                files.push(p.clone());
            }
        }
        files.truncate(rf_isletlan::proto::MAX_FILES);
        Outgoing { only_folders: files.is_empty() && !paths.is_empty(), files, total, ..Outgoing::dragging() }
    }

    /// The device list shows (files dropped, none chosen yet).
    pub fn picking(&self) -> bool {
        !self.files.is_empty() && self.to.is_none()
    }

    pub fn sending(&self) -> bool {
        self.to.is_some() && self.result.is_none()
    }

    pub fn fraction(&self) -> f32 {
        if self.total == 0 { if self.result == Some(SendResult::Delivered) { 1.0 } else { 0.0 } } else { (self.done as f32 / self.total as f32).clamp(0.0, 1.0) }
    }
}

/// Where an offer that came in is at.
#[derive(Clone, Debug, PartialEq)]
pub enum InState {
    Asking,
    Receiving { done: u64, total: u64 },
    /// All here (none for a text, which was copied).
    Done(Vec<PathBuf>),
    Failed,
    /// Not answered in time.
    Expired,
}

pub struct Incoming {
    pub offer: Offer,
    pub state: InState,
    /// When the state last changed (`backdrop::now_ms`).
    pub since: u64,
}

impl Incoming {
    /// How long the island keeps showing it once it ended (ms); `None` while it is still going.
    pub fn linger_ms(&self) -> Option<u64> {
        match self.state {
            InState::Asking | InState::Receiving { .. } => None,
            InState::Done(_) => Some(8000),
            InState::Failed | InState::Expired => Some(4000),
        }
    }

    pub fn fraction(&self) -> f32 {
        match self.state {
            InState::Receiving { done, total } if total > 0 => (done as f32 / total as f32).clamp(0.0, 1.0),
            InState::Done(_) => 1.0,
            _ => 0.0,
        }
    }
}

/// "512 B", "1.5 KB", "12.3 MB", "4.0 GB".
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{v:.1} {}", UNITS[u])
}

/// The files of an offer in one line: the first names, then how many more ("a.jpg, b.txt +3").
pub fn names_line(names: &[&str], shown: usize) -> String {
    let mut s = names.iter().take(shown).copied().collect::<Vec<_>>().join(", ");
    if names.len() > shown {
        s.push_str(&format!(" +{}", names.len() - shown));
    }
    s
}

/// A text offer in a few words: its first line, cut at `max` characters.
pub fn text_preview(text: &str, max: usize) -> String {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if first.chars().count() > max { format!("{}…", first.chars().take(max).collect::<String>()) } else { first.to_string() }
}

/// This PC's name as the other devices show it (Islet sends the computer's name).
pub fn computer_name() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok().map(|n| rf_isletlan::proto::display_name(&n)).filter(|n| !n.is_empty()).unwrap_or_else(|| "PC".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_names_read_well() {
        assert_eq!(size_text(0), "0 B");
        assert_eq!(size_text(1536), "1.5 KB");
        assert_eq!(size_text(12_900_000), "12.3 MB");
        assert_eq!(names_line(&["a.jpg", "b.txt", "c", "d"], 2), "a.jpg, b.txt +2");
        assert_eq!(names_line(&["a.jpg"], 2), "a.jpg");
        assert_eq!(text_preview("\n  hello world  \nsecond", 5), "hello…");
        assert_eq!(text_preview("hi", 5), "hi");
    }

    #[test]
    fn a_drop_keeps_files_only() {
        let dir = std::env::temp_dir().join(format!("islet-share-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.txt");
        std::fs::write(&f, b"abc").unwrap();
        let o = Outgoing::dropped(&[f.clone(), dir.clone()]);
        assert_eq!((o.files.len(), o.total, o.only_folders, o.picking()), (1, 3, false, true));
        let o = Outgoing::dropped(std::slice::from_ref(&dir));
        assert!(o.only_folders && !o.picking());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_has_ended_goes_after_a_while() {
        let offer = Offer { id: 1, from: "x".into(), avatar: None, files: Vec::new(), text: None, total: 10 };
        let mut i = Incoming { offer, state: InState::Asking, since: 0 };
        assert_eq!(i.linger_ms(), None);
        i.state = InState::Receiving { done: 5, total: 10 };
        assert_eq!(i.fraction(), 0.5);
        i.state = InState::Failed;
        assert_eq!(i.linger_ms(), Some(4000));
    }
}
