//! HyperDownload's downloads on the island: what the add-on (aria2's JSON-RPC) says, read into the list the island shows, and the
//! downloads that ended between two looks. Pure and tested; the island's thread asks the add-on (`Island::watch_downloads`).

use std::collections::HashSet;
use std::path::PathBuf;

use serde_json::Value;

/// What the island asks for each download (`tellActive`, `tellWaiting`, `tellStatus`).
pub const KEYS: [&str; 8] = ["gid", "status", "totalLength", "completedLength", "downloadSpeed", "files", "bittorrent", "errorMessage"];

/// How often the add-on is asked while something downloads, and while nothing does (ms).
pub const LOOK_BUSY_MS: u64 = 500;
pub const LOOK_IDLE_MS: u64 = 2000;

/// The waiting and paused ones asked for at most.
pub const WAITING_MAX: u64 = 20;

/// One download the add-on has.
#[derive(Clone, Debug, PartialEq)]
pub struct Dl {
    pub gid: String,
    pub name: String,
    /// Bytes in all (0: not known yet) and done; bytes a second now.
    pub total: u64,
    pub done: u64,
    pub speed: u64,
    pub paused: bool,
    /// The file, once known.
    pub path: Option<PathBuf>,
}

impl Dl {
    /// 0 to 1 (0 while the size is not known).
    pub fn fraction(&self) -> f32 {
        if self.total == 0 { 0.0 } else { (self.done as f64 / self.total as f64).clamp(0.0, 1.0) as f32 }
    }
}

/// A download that left the list: finished (`ok`) or failed.
#[derive(Clone, Debug, PartialEq)]
pub struct Ended {
    pub name: String,
    pub path: Option<PathBuf>,
    pub ok: bool,
}

fn num(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_str).and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// A download's name: its file's, else the torrent's, else the link's last part.
fn name_of(v: &Value) -> (String, Option<PathBuf>) {
    let first = v.get("files").and_then(Value::as_array).and_then(|f| f.first());
    let path = first.and_then(|f| f.get("path")).and_then(Value::as_str).filter(|p| !p.is_empty()).map(PathBuf::from);
    // (aria2 may write either slash)
    if let Some(n) = path.as_ref().and_then(|p| p.to_str()).and_then(|p| p.rsplit(['/', '\\']).next()).filter(|n| !n.is_empty()) {
        return (n.to_string(), path);
    }
    if let Some(n) = v.pointer("/bittorrent/info/name").and_then(Value::as_str).filter(|n| !n.is_empty()) {
        return (n.to_string(), path);
    }
    let uri = first.and_then(|f| f.get("uris")).and_then(Value::as_array).and_then(|u| u.first()).and_then(|u| u.get("uri")).and_then(Value::as_str).unwrap_or_default();
    let tail = uri.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let name = if tail.is_empty() || tail.contains(':') { "…".to_string() } else { super::phone::percent_decode(tail) };
    (name, path)
}

/// One download from aria2's answer.
pub fn read(v: &Value) -> Option<Dl> {
    let gid = v.get("gid").and_then(Value::as_str)?.to_string();
    let (name, path) = name_of(v);
    Some(Dl { gid, name, total: num(v, "totalLength"), done: num(v, "completedLength"), speed: num(v, "downloadSpeed"), paused: v.get("status").and_then(Value::as_str) == Some("paused"), path })
}

/// The downloads under way from `tellActive` and `tellWaiting` (a torrent that is only seeding, its file complete, is not shown).
pub fn list(active: &Value, waiting: &Value) -> Vec<Dl> {
    let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
    arr(active)
        .iter()
        .chain(arr(waiting).iter())
        .filter_map(read)
        .filter(|d| !(d.total > 0 && d.done >= d.total))
        .collect()
}

/// The downloads that were in `before` and are not in `now` (their status is asked for then).
pub fn gone<'a>(before: &'a [Dl], now: &[Dl]) -> Vec<&'a Dl> {
    let here: HashSet<&str> = now.iter().map(|d| d.gid.as_str()).collect();
    before.iter().filter(|d| !here.contains(d.gid.as_str())).collect()
}

/// How a download that left the list ended, from `tellStatus` (`None`: removed by the user, or no answer: nothing to say).
pub fn ended(last: &Dl, status: Option<&Value>) -> Option<Ended> {
    let v = status?;
    let s = v.get("status").and_then(Value::as_str).unwrap_or_default();
    let (name, path) = match read(v) {
        Some(d) if d.name != "…" => (d.name, d.path.or(last.path.clone())),
        _ => (last.name.clone(), last.path.clone()),
    };
    let (total, done) = (num(v, "totalLength"), num(v, "completedLength"));
    match s {
        "complete" => Some(Ended { name, path, ok: true }),
        // (a torrent goes on seeding once its files are whole)
        "active" if total > 0 && done >= total => Some(Ended { name, path, ok: true }),
        "error" => Some(Ended { name, path, ok: false }),
        _ => None,
    }
}

/// All of them as one: the name (one file's, or "3 files"), bytes done and in all, the speed.
pub fn total(list: &[Dl], files: &str) -> Option<(String, u64, u64, u64)> {
    match list {
        [] => None,
        [one] => Some((one.name.clone(), one.done, one.total, one.speed)),
        many => Some((format!("{} {files}", many.len()), many.iter().map(|d| d.done).sum(), many.iter().map(|d| d.total).sum(), many.iter().map(|d| d.speed).sum())),
    }
}

/// "45%", or "–" while the size is not known.
pub fn percent_text(done: u64, total: u64) -> String {
    if total == 0 { "–".to_string() } else { format!("{}%", (done as f64 * 100.0 / total as f64).floor().min(100.0) as u32) }
}

/// "120.0 MB / 260.0 MB" (only what is done while the size is not known).
pub fn bytes_text(done: u64, total: u64) -> String {
    if total == 0 { super::share::size_text(done) } else { format!("{} / {}", super::share::size_text(done), super::share::size_text(total)) }
}

/// The time left at this speed ("1:05", "1:02:03"), when it can be told.
pub fn left_text(done: u64, total: u64, speed: u64) -> Option<String> {
    if total == 0 || speed == 0 || done >= total {
        return None;
    }
    let s = (total - done).div_ceil(speed);
    Some(if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(gid: &str, status: &str, total: u64, done: u64, path: &str) -> Value {
        json!({ "gid": gid, "status": status, "totalLength": total.to_string(), "completedLength": done.to_string(), "downloadSpeed": "1000",
                "files": [{ "path": path, "uris": [{ "uri": "https://example.com/dl/My%20File.zip?x=1" }] }] })
    }

    #[test]
    fn reads_the_list_and_names() {
        let active = json!([item("a", "active", 200, 50, "C:\\Downloads\\big.iso"), item("b", "active", 0, 0, ""), item("s", "active", 10, 10, "C:\\seed.bin")]);
        let waiting = json!([item("c", "paused", 100, 10, "C:\\Downloads\\c.mp4")]);
        let l = list(&active, &waiting);
        assert_eq!(l.iter().map(|d| d.gid.as_str()).collect::<Vec<_>>(), ["a", "b", "c"], "a seeding torrent is not shown");
        assert_eq!(l[0].name, "big.iso");
        assert_eq!(l[1].name, "My File.zip", "before the file is known: the link's name");
        assert!(l[2].paused && !l[0].paused);
        assert_eq!(l[0].fraction(), 0.25);
        let t = json!({ "gid": "t", "status": "active", "totalLength": "0", "completedLength": "0", "downloadSpeed": "0", "files": [{ "path": "", "uris": [] }], "bittorrent": { "info": { "name": "Ubuntu" } } });
        assert_eq!(read(&t).unwrap().name, "Ubuntu");
    }

    #[test]
    fn tells_how_a_download_ended() {
        let before = list(&json!([item("a", "active", 200, 150, "C:\\a.iso"), item("b", "active", 100, 10, "C:\\b.bin")]), &json!([]));
        let now = list(&json!([item("b", "active", 100, 20, "C:\\b.bin")]), &json!([]));
        let g = gone(&before, &now);
        assert_eq!(g.len(), 1);
        assert_eq!(ended(g[0], Some(&item("a", "complete", 200, 200, "C:\\a.iso"))), Some(Ended { name: "a.iso".into(), path: Some("C:\\a.iso".into()), ok: true }));
        assert_eq!(ended(g[0], Some(&item("a", "error", 200, 150, "C:\\a.iso"))).map(|e| e.ok), Some(false));
        assert_eq!(ended(g[0], Some(&item("a", "removed", 200, 150, "C:\\a.iso"))), None, "cancelled: nothing to say");
        assert_eq!(ended(g[0], Some(&item("a", "active", 200, 200, "C:\\a.iso"))).map(|e| e.ok), Some(true), "a torrent seeding");
        assert_eq!(ended(g[0], None), None);
    }

    #[test]
    fn texts() {
        assert_eq!(percent_text(45, 100), "45%");
        assert_eq!(percent_text(99_999, 100_000), "99%");
        assert_eq!(percent_text(5, 0), "–");
        assert_eq!(bytes_text(120 * 1024 * 1024, 260 * 1024 * 1024), "120.0 MB / 260.0 MB");
        assert_eq!(left_text(0, 65_000, 1000).as_deref(), Some("1:05"));
        assert_eq!(left_text(0, 3_723_000, 1000).as_deref(), Some("1:02:03"));
        assert_eq!(left_text(10, 100, 0), None);
        let a = list(&json!([item("a", "active", 200, 50, "C:\\a"), item("b", "active", 100, 50, "C:\\b")]), &json!([]));
        assert_eq!(total(&a, "files"), Some(("2 files".to_string(), 100, 300, 2000)));
        assert_eq!(total(&a[..1], "files").unwrap().0, "a");
        assert_eq!(total(&[], "files"), None);
    }
}
