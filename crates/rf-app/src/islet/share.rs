//! Sending and receiving files on the island (Islet's LAN sharing, `rf_isletlan`): what a send and an offer that came in are at, and the
//! texts they show. Pure and tested; the island (`island.rs`) drives them and `views.rs` draws them.
//!
//! SENDING: files dragged onto the island make it a drop target; let go, it lists the devices on the network (Islet open on a PC or a
//! phone, on the same Wi-Fi) and a click on one sends them, with the progress on the island. A folder goes as a zip of it (made in a
//! temporary folder when the send starts, gone after it). A phone without Islet takes them from a QR code (`phone.rs`).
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
    /// Folders dropped: each goes as a zip.
    pub folders: Vec<PathBuf>,
    /// The size of the files (the folders' is known once they are zipped).
    pub total: u64,
    /// Something dropped that cannot be sent (nothing that is a file or a folder).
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
        Outgoing { files: Vec::new(), folders: Vec::new(), total: 0, only_folders: false, to: None, done: 0, result: None, ended_at: 0, cancel: Arc::new(AtomicBool::new(false)) }
    }

    /// The files and folders of a drop, and the files' size.
    pub fn dropped(paths: &[PathBuf]) -> Outgoing {
        let (mut files, mut folders) = (Vec::new(), Vec::new());
        let mut total = 0;
        for p in paths {
            match std::fs::metadata(p) {
                Ok(m) if m.is_file() => {
                    total += m.len();
                    files.push(p.clone());
                }
                Ok(m) if m.is_dir() => folders.push(p.clone()),
                _ => {}
            }
        }
        folders.truncate(rf_isletlan::proto::MAX_FILES);
        files.truncate(rf_isletlan::proto::MAX_FILES - folders.len());
        Outgoing { only_folders: files.is_empty() && folders.is_empty() && !paths.is_empty(), files, folders, total, ..Outgoing::dragging() }
    }

    /// Something was dropped that can be sent.
    pub fn has_any(&self) -> bool {
        !self.files.is_empty() || !self.folders.is_empty()
    }

    /// The device list shows (files dropped, none chosen yet).
    pub fn picking(&self) -> bool {
        self.has_any() && self.to.is_none()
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
    /// Coming the rustyfiles way (`rf_nearby`): its offer there (the card's offer is made from it, by its transfer).
    pub rf: Option<rf_nearby::Offer>,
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

/// Zips each folder into `into` (`<name>.zip`, numbered when two have one name); the zips, in order. Stops at the first that fails.
pub fn zip_folders(folders: &[PathBuf], into: &std::path::Path, cancel: &AtomicBool) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(into)?;
    let mut out = Vec::new();
    for f in folders {
        let name = f.file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "folder".into());
        let zip = super::phone::unique_path(into, &format!("{name}.zip"));
        zip_folder(f, &zip, cancel)?;
        out.push(zip);
    }
    Ok(out)
}

/// One folder as a zip, its own name the zip's top folder (empty folders kept).
pub fn zip_folder(dir: &std::path::Path, to: &std::path::Path, cancel: &AtomicBool) -> std::io::Result<()> {
    use std::io::Write as _;
    let top = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "folder".into());
    let file = std::fs::File::create(to)?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let mut stack = vec![(dir.to_path_buf(), top)];
    while let Some((at, inside)) = stack.pop() {
        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled"));
        }
        zip.add_directory(format!("{inside}/"), opts).map_err(std::io::Error::other)?;
        for e in std::fs::read_dir(&at)?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let path = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                stack.push((path, format!("{inside}/{name}")));
            } else if kind.is_file() {
                zip.start_file(format!("{inside}/{name}"), opts).map_err(std::io::Error::other)?;
                let mut src = std::fs::File::open(&path)?;
                std::io::copy(&mut src, &mut zip)?;
            }
        }
    }
    zip.finish().map_err(std::io::Error::other)?.flush()
}

/// Whether a file is a picture the island can show small (a received file's preview).
pub fn is_picture(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "gif", "webp", "bmp"].iter().any(|x| x.eq_ignore_ascii_case(e)))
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
/// A rustyfiles offer as the island's card shows one (by its transfer, the id its progress and its end come with).
pub fn offer_of(o: &rf_nearby::Offer) -> Offer {
    Offer {
        id: o.transfer,
        from: o.from_name.clone(),
        avatar: None,
        files: o.names.iter().map(|n| rf_isletlan::proto::FileEntry { name: n.clone(), size: 0 }).collect(),
        text: None,
        total: o.total_bytes,
    }
}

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
    fn a_drop_keeps_files_and_folders_and_a_folder_goes_as_a_zip() {
        let dir = std::env::temp_dir().join(format!("islet-share-{}", std::process::id()));
        let inner = dir.join("Photos");
        std::fs::create_dir_all(inner.join("sub")).unwrap();
        let f = dir.join("a.txt");
        std::fs::write(&f, b"abc").unwrap();
        std::fs::write(inner.join("x.txt"), b"xx").unwrap();
        std::fs::write(inner.join("sub").join("y.txt"), b"yyy").unwrap();
        let o = Outgoing::dropped(&[f.clone(), inner.clone()]);
        assert_eq!((o.files.len(), o.folders.len(), o.total, o.only_folders, o.picking()), (1, 1, 3, false, true));
        let o = Outgoing::dropped(std::slice::from_ref(&inner));
        assert!(!o.only_folders && o.picking());
        assert!(Outgoing::dropped(&[dir.join("missing")]).only_folders);
        let zips = zip_folders(std::slice::from_ref(&inner), &dir.join("out"), &AtomicBool::new(false)).unwrap();
        assert_eq!(zips, vec![dir.join("out").join("Photos.zip")]);
        let mut z = zip::ZipArchive::new(std::fs::File::open(&zips[0]).unwrap()).unwrap();
        let mut names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect();
        names.sort();
        assert_eq!(names, ["Photos/", "Photos/sub/", "Photos/sub/y.txt", "Photos/x.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_has_ended_goes_after_a_while() {
        let offer = Offer { id: 1, from: "x".into(), avatar: None, files: Vec::new(), text: None, total: 10 };
        let mut i = Incoming { offer, rf: None, state: InState::Asking, since: 0 };
        assert_eq!(i.linger_ms(), None);
        i.state = InState::Receiving { done: 5, total: 10 };
        assert_eq!(i.fraction(), 0.5);
        i.state = InState::Failed;
        assert_eq!(i.linger_ms(), Some(4000));
    }
}
