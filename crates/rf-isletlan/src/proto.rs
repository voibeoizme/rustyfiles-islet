//! The wire format of Islet's file sharing (Islet 1.0.8, `Core/Lan/LanFileService.cs`), pure and tested: the beacon, the offer and the
//! answer, all JSON with camelCase names (.NET's web defaults), and the checks the Islet app makes on what it reads.

use serde::{Deserialize, Serialize};

/// The beacon's `app`.
pub const APP: &str = "islet-files";
/// The UDP port beacons are sent to.
pub const BEACON_PORT: u16 = 47293;
/// The TCP port offers come in on (another one when it is taken; the beacon tells which).
pub const PORT: u16 = 47294;
pub const MAX_FILES: usize = 100;
/// 1 TiB.
pub const MAX_SIZE: u64 = 1 << 40;
/// A text offer's length at most (UTF-16 units, as .NET counts).
pub const MAX_TEXT: usize = 10_000;
/// A JSON line's length at most.
pub const MAX_LINE: usize = 64 * 1024;
/// The beacon's `device` of a phone (Islet for Android); a PC says "pc".
pub const DEVICE_PHONE: &str = "phone";
pub const DEVICE_PC: &str = "pc";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Beacon {
    pub app: String,
    pub v: i64,
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub port: i64,
    #[serde(default)]
    pub bye: bool,
    /// SHA-256 of the TLS certificate (DER), upper-case hex: a sender pins it.
    #[serde(default)]
    pub cert: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub device: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WireFile {
    pub name: String,
    pub size: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OfferMsg {
    pub v: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub files: Option<Vec<Option<WireFile>>>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct OkMsg {
    #[serde(default)]
    pub ok: bool,
}

/// A file of an offer, once checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub size: u64,
}

/// What an offer asks, once checked: files, or a text (then `files` is empty).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub from: String,
    pub avatar: Option<String>,
    pub files: Vec<FileEntry>,
    pub text: Option<String>,
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Unicode's format characters (category Cf), which can hide or reorder what a name shows.
fn is_format(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x0600..=0x0605 | 0x061C | 0x06DD | 0x070F | 0x0890..=0x0891 | 0x08E2 | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E
        | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3
        | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F)
}

/// A device's name as shown: no control or format characters, 64 UTF-16 units at most, trimmed (Islet's `DisplayNames.Sanitize`).
pub fn display_name(name: &str) -> String {
    let mut out = String::new();
    let mut len = 0;
    for c in name.chars().filter(|&c| !c.is_control() && !is_format(c)) {
        if len + c.len_utf16() > 64 {
            break;
        }
        len += c.len_utf16();
        out.push(c);
    }
    out.trim().to_string()
}

/// An avatar id Islet knows (`fox`, `fox-royal`, `img-<32 hex>`), or none.
pub fn avatar_id(v: Option<&str>) -> Option<String> {
    let v = v?;
    if v.len() > 36 {
        return None;
    }
    let ok = if let Some(hex) = v.strip_prefix("img-") {
        hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    } else {
        let base = v.strip_suffix("-royal").unwrap_or(v);
        !base.is_empty() && base.bytes().all(|b| b.is_ascii_lowercase())
    };
    ok.then(|| v.to_string())
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The name a received file is saved under: the last part of what the sender called it (no folders), without format characters, and
/// made safe for Windows (no `<>:"/\|?*` or control characters, no trailing dots or spaces, no device name such as `CON`). `None`
/// for a name Islet itself turns away (empty, `.`, `..`, longer than 255).
pub fn file_name(name: &str) -> Option<String> {
    let clean: String = name.chars().filter(|&c| !is_format(c)).collect();
    let last = clean.rsplit(['/', '\\']).next().unwrap_or("").trim();
    if last.is_empty() || utf16_len(last) > 255 || last == "." || last == ".." {
        return None;
    }
    let mut safe: String = last.chars().map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') { '_' } else { c }).collect();
    while safe.ends_with(['.', ' ']) {
        safe.pop();
    }
    if safe.is_empty() {
        safe = "_".into();
    }
    let stem = safe.split('.').next().unwrap_or("").trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
        safe.insert(0, '_');
    }
    Some(safe)
}

/// Reads a beacon (`None` for anything that is not one of Islet's): the name is cleaned.
pub fn parse_beacon(datagram: &[u8]) -> Option<Beacon> {
    let mut b: Beacon = serde_json::from_slice(datagram).ok()?;
    if b.app != APP || b.v != 1 || !(1..=65535).contains(&b.port) || b.id.is_empty() || utf16_len(&b.id) > 64 {
        return None;
    }
    b.name = display_name(&b.name);
    Some(b)
}

/// Reads an offer the way Islet does: a text (1 to 10 000 characters, no files) or 1 to 100 files of at most 1 TiB with a usable name.
pub fn parse_offer(line: &[u8]) -> Option<Asked> {
    let m: OfferMsg = serde_json::from_slice(line).ok()?;
    if m.v != 1 {
        return None;
    }
    let from = Some(display_name(&m.name)).filter(|n| !n.is_empty()).unwrap_or_else(|| "?".into());
    let avatar = avatar_id(m.avatar.as_deref());
    let files = m.files?;
    if let Some(text) = m.text {
        let n = utf16_len(&text);
        return (n > 0 && n <= MAX_TEXT && files.is_empty()).then_some(Asked { from, avatar, files: Vec::new(), text: Some(text) });
    }
    if files.is_empty() || files.len() > MAX_FILES {
        return None;
    }
    let mut out = Vec::with_capacity(files.len());
    for f in files {
        let f = f?;
        let name = file_name(&f.name)?;
        if f.size < 0 || f.size as u64 > MAX_SIZE {
            return None;
        }
        out.push(FileEntry { name, size: f.size as u64 });
    }
    Some(Asked { from, avatar, files: out, text: None })
}

/// A JSON message as a line.
pub fn line<T: Serialize>(msg: &T) -> Vec<u8> {
    let mut v = serde_json::to_vec(msg).unwrap_or_default();
    v.push(b'\n');
    v
}

pub fn read_ok(line: &[u8]) -> bool {
    serde_json::from_slice::<OkMsg>(line).is_ok_and(|m| m.ok)
}

/// `name.ext`, `name (1).ext`, `name (2).ext`...: the `n`-th try at a free name.
pub fn numbered(name: &str, n: u32) -> String {
    if n == 0 {
        return name.to_string();
    }
    match name.rfind('.').filter(|&i| i > 0) {
        Some(i) => format!("{} ({n}){}", &name[..i], &name[i..]),
        None => format!("{name} ({n})"),
    }
}

/// Upper-case hex (the certificate hash as .NET writes it).
pub fn hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beacons_are_read_like_islet_writes_them() {
        let j = br#"{"app":"islet-files","v":1,"id":"0f3c","name":"PHAMK\u200B-PC ","port":47294,"bye":false,"cert":"AB12","avatar":null,"device":"phone"}"#;
        let b = parse_beacon(j).unwrap();
        assert_eq!(b.name, "PHAMK-PC");
        assert_eq!(b.device.as_deref(), Some("phone"));
        assert_eq!(b.cert.as_deref(), Some("AB12"));
        // an older app leaves the new fields out
        assert!(parse_beacon(br#"{"app":"islet-files","v":1,"id":"x","name":"a","port":5,"bye":true}"#).unwrap().bye);
        assert!(parse_beacon(br#"{"app":"other","v":1,"id":"x","name":"a","port":5}"#).is_none());
        assert!(parse_beacon(br#"{"app":"islet-files","v":1,"id":"x","name":"a","port":70000}"#).is_none());
        assert!(parse_beacon(b"junk").is_none());
        let ours = Beacon { app: APP.into(), v: 1, id: "id".into(), name: "PC".into(), port: 1, bye: false, cert: None, avatar: None, device: Some(DEVICE_PC.into()) };
        let s = String::from_utf8(line(&ours)).unwrap();
        assert!(s.starts_with(r#"{"app":"islet-files","v":1,"id":"id","name":"PC","port":1,"bye":false"#) && s.ends_with('\n'));
    }

    #[test]
    fn offers_are_checked_like_islet_does() {
        let a = parse_offer(br#"{"v":1,"name":"Phone","files":[{"name":"../../x/photo.jpg","size":10},{"name":"C:\\a\\b.txt","size":0}],"avatar":"fox-royal","text":null}"#).unwrap();
        assert_eq!(a.files, vec![FileEntry { name: "photo.jpg".into(), size: 10 }, FileEntry { name: "b.txt".into(), size: 0 }]);
        assert_eq!(a.avatar.as_deref(), Some("fox-royal"));
        let t = parse_offer(br#"{"v":1,"name":"","files":[],"text":"hello"}"#).unwrap();
        assert_eq!((t.from.as_str(), t.text.as_deref()), ("?", Some("hello")));
        assert!(parse_offer(br#"{"v":1,"name":"a","files":[],"text":""}"#).is_none());
        assert!(parse_offer(br#"{"v":1,"name":"a","files":[{"name":"a","size":1}],"text":"x"}"#).is_none());
        assert!(parse_offer(br#"{"v":1,"name":"a","files":[]}"#).is_none());
        assert!(parse_offer(br#"{"v":1,"name":"a","files":[{"name":"..","size":1}]}"#).is_none());
        assert!(parse_offer(br#"{"v":1,"name":"a","files":[{"name":"a","size":-1}]}"#).is_none());
        assert!(parse_offer(br#"{"v":1,"name":"a","files":[null]}"#).is_none());
        assert!(parse_offer(br#"{"v":2,"name":"a","files":[{"name":"a","size":1}]}"#).is_none());
        let many = format!(r#"{{"v":1,"name":"a","files":[{}]}}"#, vec![r#"{"name":"a","size":1}"#; 101].join(","));
        assert!(parse_offer(many.as_bytes()).is_none());
    }

    #[test]
    fn names_are_safe_on_windows() {
        assert_eq!(file_name("a/b\\c.txt").as_deref(), Some("c.txt"));
        assert_eq!(file_name("what?.txt").as_deref(), Some("what_.txt"));
        assert_eq!(file_name("x.txt:Zone.Identifier").as_deref(), Some("x.txt_Zone.Identifier"));
        assert_eq!(file_name("con.txt").as_deref(), Some("_con.txt"));
        assert_eq!(file_name("a. . ").as_deref(), Some("a"));
        assert_eq!(file_name("...x").as_deref(), Some("...x"));
        assert_eq!(file_name("dir/"), None);
        assert_eq!(file_name(".."), None);
        assert_eq!(file_name(&"a".repeat(256)), None);
    }

    #[test]
    fn avatars_and_names() {
        assert_eq!(avatar_id(Some("cat")).as_deref(), Some("cat"));
        assert_eq!(avatar_id(Some(&format!("img-{}", "a1".repeat(16)))).is_some(), true);
        assert_eq!(avatar_id(Some("Cat")), None);
        assert_eq!(avatar_id(Some("img-zz")), None);
        assert_eq!(display_name(&"é".repeat(80)).chars().count(), 64);
        assert_eq!(numbered("a.txt", 0), "a.txt");
        assert_eq!(numbered("a.tar.gz", 2), "a.tar (2).gz");
        assert_eq!(numbered(".env", 1), ".env (1)");
        assert_eq!(numbered("README", 3), "README (3)");
        assert!(read_ok(br#"{"ok":true}"#) && !read_ok(br#"{"ok":false}"#) && !read_ok(b"x"));
        assert_eq!(hex_upper(&[0xab, 0x01]), "AB01");
    }
}
