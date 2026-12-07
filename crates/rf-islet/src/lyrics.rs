//! Synced lyrics for the song playing, from free sources (as Islet did): LRCLIB first (`lrclib.net`, open and keyless), NetEase's public
//! API (`music.163.com`) when LRCLIB has none. Only the song's title, artist and length are sent. The LRC text is parsed here (pure and
//! tested); the fetch blocks and is called from a background task.

use serde_json::Value;

/// One timed line.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub at_ms: u64,
    pub text: String,
}

/// Parses LRC: `[mm:ss.xx]text`, several stamps on one line, `[offset:+/-ms]`; tags like `[ar:...]` are left out. Sorted by time.
pub fn parse_lrc(lrc: &str) -> Vec<Line> {
    let mut offset: i64 = 0;
    let mut out = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(body) = rest.strip_prefix('[') {
            let Some(end) = body.find(']') else { break };
            let tag = &body[..end];
            if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.trim().parse().unwrap_or(0);
            } else if let Some(ms) = stamp_ms(tag) {
                stamps.push(ms);
            }
            rest = &body[end + 1..];
        }
        let text = rest.trim().to_string();
        for ms in stamps {
            // (a positive offset in LRC means the lyrics come earlier)
            out.push(Line { at_ms: (ms as i64 - offset).max(0) as u64, text: text.clone() });
        }
    }
    out.sort_by_key(|l| l.at_ms);
    out
}

/// `mm:ss`, `mm:ss.xx` or `mm:ss.xxx` as ms.
fn stamp_ms(tag: &str) -> Option<u64> {
    let (m, s) = tag.split_once(':')?;
    let m: u64 = m.trim().parse().ok()?;
    let (sec, frac) = s.split_once(['.', ':']).unwrap_or((s, "0"));
    let sec: u64 = sec.trim().parse().ok()?;
    let frac = frac.trim();
    if frac.is_empty() || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let ms = match frac.len() {
        1 => frac.parse::<u64>().ok()? * 100,
        2 => frac.parse::<u64>().ok()? * 10,
        _ => frac[..3].parse::<u64>().ok()?,
    };
    Some(m * 60_000 + sec * 1000 + ms)
}

/// The line being sung at `pos_ms` (the last one that has started). `None` before the first.
pub fn current(lines: &[Line], pos_ms: u64) -> Option<usize> {
    let n = lines.partition_point(|l| l.at_ms <= pos_ms);
    n.checked_sub(1)
}

/// Percent-encoding for a query value (RFC 3986 unreserved characters stay).
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn lrclib_get_url(title: &str, artist: &str, duration_ms: u64) -> String {
    let mut u = format!("https://lrclib.net/api/get?track_name={}&artist_name={}", encode(title), encode(artist));
    if duration_ms > 0 {
        u.push_str(&format!("&duration={}", (duration_ms + 500) / 1000));
    }
    u
}

pub fn lrclib_search_url(title: &str, artist: &str) -> String {
    format!("https://lrclib.net/api/search?track_name={}&artist_name={}", encode(title), encode(artist))
}

/// The synced lyrics of an LRCLIB answer: one record (`/api/get`) or the first of a list that has them (`/api/search`).
pub fn from_lrclib(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let synced = |r: &Value| r.get("syncedLyrics").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_string);
    match &v {
        Value::Array(list) => list.iter().find_map(synced),
        other => synced(other),
    }
}

pub fn netease_search_url(title: &str, artist: &str) -> String {
    format!("https://music.163.com/api/search/get?s={}&type=1&limit=1", encode(&format!("{title} {artist}").trim().to_string()))
}

/// The first song's id of a NetEase search answer.
pub fn netease_song_id(json: &str) -> Option<u64> {
    let v: Value = serde_json::from_str(json).ok()?;
    v.pointer("/result/songs/0/id")?.as_u64()
}

pub fn netease_lyric_url(id: u64) -> String {
    format!("https://music.163.com/api/song/lyric?id={id}&lv=1&kv=1&tv=-1")
}

/// The LRC of a NetEase lyric answer (only when it is timed).
pub fn from_netease(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let lrc = v.pointer("/lrc/lyric")?.as_str()?;
    (!parse_lrc(lrc).is_empty()).then(|| lrc.to_string())
}

/// Fetches the lyrics of a song (blocking: a background task). Empty when no source has timed lyrics for it, or offline.
pub fn fetch(title: &str, artist: &str, duration_ms: u64) -> Vec<Line> {
    let title = title.trim();
    if title.is_empty() {
        return Vec::new();
    }
    let get = |url: &str| rf_win::weather::http_get(url, 6000).ok();
    let lrc = get(&lrclib_get_url(title, artist, duration_ms))
        .and_then(|j| from_lrclib(&j))
        .or_else(|| get(&lrclib_search_url(title, artist)).and_then(|j| from_lrclib(&j)))
        .or_else(|| get(&netease_search_url(title, artist)).and_then(|j| netease_song_id(&j)).and_then(|id| get(&netease_lyric_url(id))).and_then(|j| from_netease(&j)));
    let lines = lrc.map(|l| parse_lrc(&l)).unwrap_or_default();
    // a line with no words (an instrumental gap) stays: it tells when the previous line ended
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_is_read_with_its_stamps_tags_and_offset() {
        let lrc = "[ar:Someone]\n[ti:Song]\n[00:12.50]First\n[00:05.1][01:02.345]Twice\n[00:20.00]\n[offset:+500]\n[00:30.00]Late";
        let l = parse_lrc(lrc);
        let at: Vec<u64> = l.iter().map(|x| x.at_ms).collect();
        assert_eq!(at, vec![5100, 12500, 20000, 29500, 62345]);
        assert_eq!(l[0].text, "Twice");
        assert_eq!(l[2].text, "");
        assert!(parse_lrc("no stamps here\n[xx:yy]x").is_empty());
    }

    #[test]
    fn the_current_line_is_the_last_that_started() {
        let l = parse_lrc("[00:01.00]a\n[00:03.00]b\n[00:05.00]c");
        assert_eq!(current(&l, 500), None);
        assert_eq!(current(&l, 1000), Some(0));
        assert_eq!(current(&l, 4999), Some(1));
        assert_eq!(current(&l, 99_000), Some(2));
    }

    #[test]
    fn urls_are_encoded() {
        assert_eq!(encode("Sơn Tùng M-TP & co"), "S%C6%A1n%20T%C3%B9ng%20M-TP%20%26%20co");
        assert!(lrclib_get_url("A B", "C", 200_400).ends_with("track_name=A%20B&artist_name=C&duration=200"));
    }

    #[test]
    fn answers_are_read() {
        assert_eq!(from_lrclib(r#"{"syncedLyrics":"[00:01.00]x"}"#).as_deref(), Some("[00:01.00]x"));
        assert_eq!(from_lrclib(r#"{"syncedLyrics":null,"plainLyrics":"x"}"#), None);
        assert_eq!(from_lrclib(r#"[{"syncedLyrics":""},{"syncedLyrics":"[00:02.00]y"}]"#).as_deref(), Some("[00:02.00]y"));
        assert_eq!(netease_song_id(r#"{"result":{"songs":[{"id":123}]}}"#), Some(123));
        assert_eq!(from_netease(r#"{"lrc":{"lyric":"[00:01.00]z"}}"#).as_deref(), Some("[00:01.00]z"));
        assert_eq!(from_netease(r#"{"lrc":{"lyric":"plain"}}"#), None);
    }
}
