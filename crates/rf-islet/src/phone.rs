//! A phone without Islet, through its browser (Islet's "Wi-Fi QR"): the island shows a QR code of a one-time address on this PC; the
//! phone's camera opens it, on the same Wi-Fi, and nothing goes through the internet.
//!
//! RECEIVE: the page lets the phone pick photos, videos or files and send them (each file one POST of its bytes, no form parsing),
//! or send a text (it lands in this PC's clipboard). Files go to Downloads, with a new name when one is there already.
//! SEND: the page lists the files dropped on the island, each a download link.
//!
//! THE SERVER is a few lines of HTTP/1.1 over `std::net`, on a port Windows picks, for as long as the island's card is open (dropping
//! the [`Server`] ends it). Every address carries a random token, so another device on the network that guesses the port gets
//! nothing. One thread accepts, one thread serves each connection. The pure parts (the request's head, names, the pages, the QR's
//! modules) are tested.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// What the phone did.
#[derive(Debug, Clone)]
pub enum PhoneEvent {
    /// A file came and is in Downloads.
    Got(PathBuf),
    /// A text came (to be copied).
    Text(String),
    /// The phone took one of the files sent.
    Took(String),
}

/// The words of the pages (in the island's language).
#[derive(Clone, Debug, Default)]
pub struct Words {
    pub title_receive: String,
    pub title_send: String,
    pub sub: String,
    pub pick: String,
    pub send_files: String,
    pub text_hint: String,
    pub send_text: String,
    pub sent: String,
    pub text_sent: String,
    pub failed: String,
}

/// The longest text taken (bytes).
const MAX_TEXT: usize = 1 << 20;
/// The longest request head taken (bytes).
const MAX_HEAD: usize = 16 * 1024;

/// A running server; dropping it ends it.
pub struct Server {
    pub url: String,
    stop: Arc<AtomicBool>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

enum Mode {
    Receive(PathBuf),
    Send(Vec<PathBuf>),
}

/// Starts the receiving page: files go to `save_dir`.
pub fn receive(ip: &str, save_dir: PathBuf, words: Words, on_event: impl Fn(PhoneEvent) + Send + Sync + 'static) -> std::io::Result<Server> {
    start(ip, Mode::Receive(save_dir), words, on_event)
}

/// Starts the page that gives these files.
pub fn send(ip: &str, files: Vec<PathBuf>, words: Words, on_event: impl Fn(PhoneEvent) + Send + Sync + 'static) -> std::io::Result<Server> {
    start(ip, Mode::Send(files), words, on_event)
}

fn start(ip: &str, mode: Mode, words: Words, on_event: impl Fn(PhoneEvent) + Send + Sync + 'static) -> std::io::Result<Server> {
    let listener = TcpListener::bind(("0.0.0.0", 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let token = token();
    let url = format!("http://{ip}:{port}/{token}/");
    let stop = Arc::new(AtomicBool::new(false));
    let shared = Arc::new((mode, words, token, on_event));
    let s = stop.clone();
    std::thread::Builder::new().name("islet-phone".into()).spawn(move || {
        while !s.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((conn, _)) => {
                    let shared = shared.clone();
                    let s = s.clone();
                    let _ = std::thread::Builder::new().name("islet-phone-conn".into()).spawn(move || {
                        let (mode, words, token, on_event) = &*shared;
                        let _ = conn.set_nonblocking(false);
                        let _ = conn.set_read_timeout(Some(Duration::from_secs(60)));
                        if let Err(e) = serve(conn, mode, words, token, on_event, &s) {
                            log::debug!("islet: phone page: {e}");
                        }
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(120)),
                Err(e) => {
                    log::warn!("islet: phone page stopped: {e}");
                    break;
                }
            }
        }
    })?;
    Ok(Server { url, stop })
}

/// A token nobody guesses: from the process' random hashing keys and the clock.
fn token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for i in 0..2u8 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_u8(i);
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out[..20].to_string()
}

/// One connection: one request (the phone opens a new one for each).
fn serve(conn: TcpStream, mode: &Mode, words: &Words, token: &str, on_event: &(impl Fn(PhoneEvent) + Send + Sync), stop: &AtomicBool) -> std::io::Result<()> {
    let mut reader = BufReader::new(conn.try_clone()?);
    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        head.extend_from_slice(&line);
        if line == b"\r\n" || line == b"\n" || head.len() > MAX_HEAD {
            break;
        }
    }
    let Some(req) = parse_head(&String::from_utf8_lossy(&head)) else { return reply(&conn, "400 Bad Request", "text/plain", b"bad request") };
    let Some(rest) = req.path.strip_prefix(&format!("/{token}/")) else { return reply(&conn, "404 Not Found", "text/plain", b"not found") };
    let (route, query) = rest.split_once('?').unwrap_or((rest, ""));
    match (mode, req.method.as_str(), route) {
        (Mode::Receive(_), "GET", "") => reply(&conn, "200 OK", "text/html; charset=utf-8", receive_page(words).as_bytes()),
        (Mode::Receive(dir), "POST", "file") => {
            let name = query.split('&').find_map(|kv| kv.strip_prefix("name=")).map(percent_decode).unwrap_or_default();
            let path = unique_path(dir, &safe_name(&name));
            let mut out = std::fs::File::create(&path)?;
            let mut left = req.length.unwrap_or(0);
            let mut buf = vec![0u8; 256 * 1024];
            while left > 0 {
                if stop.load(Ordering::SeqCst) {
                    drop(out);
                    let _ = std::fs::remove_file(&path);
                    return Ok(());
                }
                let want = left.min(buf.len() as u64) as usize;
                let n = reader.read(&mut buf[..want])?;
                if n == 0 {
                    drop(out);
                    let _ = std::fs::remove_file(&path);
                    return Ok(());
                }
                out.write_all(&buf[..n])?;
                left -= n as u64;
            }
            out.flush()?;
            on_event(PhoneEvent::Got(path));
            reply(&conn, "200 OK", "text/plain", b"ok")
        }
        (Mode::Receive(_), "POST", "text") => {
            let len = (req.length.unwrap_or(0) as usize).min(MAX_TEXT);
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body)?;
            let text = String::from_utf8_lossy(&body).to_string();
            if !text.trim().is_empty() {
                on_event(PhoneEvent::Text(text));
            }
            reply(&conn, "200 OK", "text/plain", b"ok")
        }
        (Mode::Send(files), "GET", "") => reply(&conn, "200 OK", "text/html; charset=utf-8", send_page(words, files).as_bytes()),
        (Mode::Send(files), "GET", f) if f.starts_with("f/") => {
            let Some(path) = f[2..].parse::<usize>().ok().and_then(|i| files.get(i)) else { return reply(&conn, "404 Not Found", "text/plain", b"not found") };
            let mut file = std::fs::File::open(path)?;
            let len = file.metadata()?.len();
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
            let mut w = std::io::BufWriter::new(&conn);
            write!(
                w,
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {len}\r\nContent-Disposition: attachment; filename=\"{}\"; filename*=UTF-8''{}\r\nConnection: close\r\n\r\n",
                ascii_name(&name),
                percent_encode(&name)
            )?;
            std::io::copy(&mut file, &mut w)?;
            w.flush()?;
            on_event(PhoneEvent::Took(name));
            Ok(())
        }
        _ => reply(&conn, "404 Not Found", "text/plain", b"not found"),
    }
}

fn reply(mut conn: &TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(conn, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    conn.write_all(body)?;
    conn.flush()
}

// ------------------------------------------------------------------ pure

#[derive(Debug, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    pub path: String,
    pub length: Option<u64>,
}

/// The request line and the body's length.
pub fn parse_head(head: &str) -> Option<Head> {
    let mut lines = head.lines();
    let mut first = lines.next()?.split_whitespace();
    let (method, path) = (first.next()?.to_string(), first.next()?.to_string());
    let length = lines.filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.trim().parse().ok());
    Some(Head { method, path, length })
}

/// `%XX` and `+` decoded (UTF-8).
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = |c: u8| (c as char).to_digit(16);
                match (hex(b[i + 1]), hex(b[i + 2])) {
                    (Some(h), Some(l)) => {
                        out.push((h * 16 + l) as u8);
                        i += 3;
                    }
                    _ => {
                        out.push(b'%');
                        i += 1;
                    }
                }
                continue;
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Everything but letters, digits and `-._~` as `%XX`.
pub fn percent_encode(s: &str) -> String {
    s.bytes().map(|c| if c.is_ascii_alphanumeric() || b"-._~".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect()
}

/// A name for the plain `filename=` (ASCII, no quotes).
fn ascii_name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii() && c != '"' && c != '\\' && !c.is_ascii_control() { c } else { '_' }).collect()
}

/// A file name that stays in its folder: no folders, no characters Windows refuses, never empty.
pub fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let clean: String = last.chars().map(|c| if "<>:\"|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    let clean = clean.trim().trim_matches('.').to_string();
    if clean.is_empty() { "file".into() } else { clean.chars().take(150).collect() }
}

/// `dir/name`, or `dir/name (2).ext` and on when it is there already.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| name.to_string());
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..10_000).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const STYLE: &str = "body{font-family:system-ui,-apple-system,sans-serif;margin:0;padding:20px;background:#111;color:#eee}h2{margin:4px 0}.sub{color:#999;font-size:14px;margin:0 0 16px}.box{background:#1d1d1f;border-radius:16px;padding:16px;margin-bottom:14px}.pick{display:block;padding:18px;border:1.5px dashed #555;border-radius:12px;text-align:center;color:#ccc}input[type=file]{display:none}button,.dl{display:block;width:100%;margin-top:12px;padding:13px;border:0;border-radius:12px;background:#0a84ff;color:#fff;font-size:16px;text-align:center;text-decoration:none;box-sizing:border-box}button:disabled{opacity:.4}.row{display:flex;justify-content:space-between;font-size:13px;color:#bbb;padding:4px 2px}.bar{height:6px;background:#333;border-radius:3px;margin-top:12px;overflow:hidden}.bar i{display:block;height:100%;width:0;background:#0a84ff}.st{font-size:13px;color:#9f9;margin-top:8px}textarea{width:100%;box-sizing:border-box;min-height:90px;border-radius:12px;border:1px solid #444;background:#111;color:#eee;padding:10px;font-size:15px}";

/// The page that takes files and a text.
pub fn receive_page(w: &Words) -> String {
    let js = format!(
        "const $=i=>document.getElementById(i);const f=$('f'),go=$('go'),st=$('st'),b=$('b'),list=$('list');\
const size=n=>n<1048576?(n/1024).toFixed(0)+' KB':(n/1048576).toFixed(1)+' MB';const esc=s=>s.replace(/[&<>]/g,c=>({{'&':'&amp;','<':'&lt;','>':'&gt;'}}[c]));\
f.onchange=()=>{{list.innerHTML='';for(const x of f.files){{list.innerHTML+='<div class=\"row\"><span>'+esc(x.name)+'</span><span>'+size(x.size)+'</span></div>'}}go.disabled=!f.files.length}};\
go.onclick=async()=>{{go.disabled=true;f.disabled=true;let total=0,done=0;for(const x of f.files)total+=x.size;for(const x of f.files){{\
const ok=await new Promise(r=>{{const q=new XMLHttpRequest();q.open('POST','file?name='+encodeURIComponent(x.name));\
q.upload.onprogress=e=>{{b.style.width=Math.min(100,(done+e.loaded)/Math.max(total,1)*100)+'%'}};q.onload=()=>r(q.status==200);q.onerror=()=>r(false);q.send(x)}});\
if(!ok){{st.textContent={failed:?};go.disabled=false;f.disabled=false;return}}done+=x.size}}b.style.width='100%';st.textContent={sent:?};f.disabled=false;f.value='';go.disabled=true}};\
$('gt').onclick=async()=>{{const v=$('t').value;if(!v.trim())return;try{{const r=await fetch('text',{{method:'POST',body:v,headers:{{'Content-Type':'text/plain;charset=utf-8'}}}});$('st2').textContent=r.ok?{text_sent:?}:{failed:?}}}catch(e){{$('st2').textContent={failed:?}}}}};",
        failed = w.failed,
        sent = w.sent,
        text_sent = w.text_sent,
    );
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{t}</title><style>{STYLE}</style></head><body>\
<h2>{t}</h2><p class=\"sub\">{sub}</p>\
<div class=\"box\"><label class=\"pick\" for=\"f\">{pick}</label><input id=\"f\" type=\"file\" multiple><div id=\"list\"></div><button id=\"go\" disabled>{send_files}</button><div class=\"bar\"><i id=\"b\"></i></div><div class=\"st\" id=\"st\"></div></div>\
<div class=\"box\"><textarea id=\"t\" placeholder=\"{hint}\"></textarea><button id=\"gt\">{send_text}</button><div class=\"st\" id=\"st2\"></div></div>\
<script>{js}</script></body></html>",
        t = esc(&w.title_receive),
        sub = esc(&w.sub),
        pick = esc(&w.pick),
        send_files = esc(&w.send_files),
        hint = esc(&w.text_hint),
        send_text = esc(&w.send_text),
    )
}

/// The page that gives the files.
pub fn send_page(w: &Words, files: &[PathBuf]) -> String {
    let mut rows = String::new();
    for (i, f) in files.iter().enumerate() {
        let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let size = std::fs::metadata(f).map(|m| super::share::size_text(m.len())).unwrap_or_default();
        rows.push_str(&format!("<a class=\"dl\" href=\"f/{i}\" download=\"{n}\">{n} · {size}</a>", n = esc(&name)));
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{t}</title><style>{STYLE}</style></head><body>\
<h2>{t}</h2><p class=\"sub\">{sub}</p><div class=\"box\">{rows}</div></body></html>",
        t = esc(&w.title_send),
        sub = esc(&w.sub),
    )
}

/// The QR code of a text: its side and its dark modules, row by row.
pub fn qr(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).ok()?;
    let n = code.size() as usize;
    let mut bits = Vec::with_capacity(n * n);
    for y in 0..n as i32 {
        for x in 0..n as i32 {
            bits.push(code.get_module(x, y));
        }
    }
    Some((n, bits))
}

/// This PC's address on the local network (none is sent anything to find it: a UDP socket "connected" only picks the way out).
pub fn lan_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then(|| ip.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_head_is_read() {
        let h = parse_head("POST /abc/file?name=a%20b.jpg HTTP/1.1\r\nHost: x\r\ncontent-length: 1234\r\n\r\n").unwrap();
        assert_eq!(h, Head { method: "POST".into(), path: "/abc/file?name=a%20b.jpg".into(), length: Some(1234) });
        assert_eq!(parse_head("GET / HTTP/1.1\r\n\r\n").unwrap().length, None);
        assert!(parse_head("").is_none());
    }

    #[test]
    fn names_are_decoded_and_kept_in_their_folder() {
        assert_eq!(percent_decode("%E1%BA%A2nh+1.jpg"), "Ảnh 1.jpg");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_encode("Ảnh 1.jpg"), "%E1%BA%A2nh%201.jpg");
        assert_eq!(safe_name("../../evil\\x.exe"), "x.exe");
        assert_eq!(safe_name("a:b?.txt"), "a_b_.txt");
        assert_eq!(safe_name(" .. "), "file");
    }

    #[test]
    fn a_name_already_there_gets_a_number() {
        let dir = std::env::temp_dir().join(format!("islet-phone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.jpg"), b"x").unwrap();
        assert_eq!(unique_path(&dir, "a.jpg"), dir.join("a (2).jpg"));
        assert_eq!(unique_path(&dir, "b.jpg"), dir.join("b.jpg"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pages_escape_what_they_show_and_the_qr_is_square() {
        let w = Words { title_receive: "<Send>".into(), ..Words::default() };
        assert!(receive_page(&w).contains("&lt;Send&gt;"));
        let (n, bits) = qr("http://192.168.1.5:50000/0123456789abcdef0123/").unwrap();
        assert_eq!(bits.len(), n * n);
        assert!(n >= 21);
        assert_eq!(token().len(), 20);
    }
}
