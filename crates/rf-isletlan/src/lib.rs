//! Islet's file sharing on the local network, so rustyfiles' island sends files and text to the Islet apps (Windows 1.0.x, Android)
//! and takes theirs. The protocol is Islet's own (`Core/Lan/LanFileService.cs`):
//!
//! - **Finding devices**: every 2 s each device that takes files sends a UDP beacon (JSON: `app` "islet-files", an id made at start,
//!   its name, its TCP port, the SHA-256 of its certificate, "pc" or "phone") to port 47293 by broadcast; a device not heard for 7 s
//!   is gone, and one that stops says `bye`. A beacon that changes a known device's address or certificate is ignored.
//! - **Sending**: TCP to the port told, TLS (the server's self-signed certificate pinned by the beacon's hash), then newline-ended
//!   JSON: the offer (`files` with names and sizes, or a `text`), the answer `{"ok":...}` once the person chose (2 min for files,
//!   10 min for a text), the files' bytes one after the other, and a last `{"ok":true}` once they are saved.
//! - **Receiving**: each offer is shown and waits for a yes; files go to `<name>.part` in the folder chosen and are renamed when
//!   whole, to a free name (`name (1).ext`). On Windows they are marked as coming from another computer (Mark of the Web).
//!
//! Plain threads and blocking sockets: a few at most at a time. Platform-free (tested on Linux over loopback).

pub mod proto;
pub mod tls;

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};

use crate::proto::{Asked, Beacon, FileEntry, OfferMsg, OkMsg, WireFile};

/// Ends a TLS session politely (close_notify).
macro_rules! close_tls {
    ($t:expr) => {{
        $t.conn.send_close_notify();
        let _ = $t.flush();
    }};
}

const BEACON_EVERY: Duration = Duration::from_secs(2);
const PEER_TIMEOUT: Duration = Duration::from_secs(7);
const IDLE: Duration = Duration::from_secs(30);
pub const OFFER_TIMEOUT: Duration = Duration::from_secs(120);
pub const TEXT_TIMEOUT: Duration = Duration::from_secs(600);
const MAX_WAITING: usize = 8;
const CHUNK: usize = 80 * 1024;

/// A device that takes files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub addr: SocketAddr,
    pub cert: Option<String>,
    pub avatar: Option<String>,
    pub phone: bool,
}

/// An offer that came in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub id: u64,
    pub from: String,
    pub avatar: Option<String>,
    pub files: Vec<FileEntry>,
    pub text: Option<String>,
    pub total: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The devices seen changed (the list, by name).
    Peers(Vec<Peer>),
    /// An offer waits for [`Service::answer`].
    Offer(Offer),
    /// An offer was not answered in time (or the sender left before it was).
    Expired(u64),
    /// Bytes of an accepted offer received so far.
    Progress { id: u64, done: u64, total: u64 },
    /// An accepted offer is all here: the files saved (none for a text).
    Received { id: u64, paths: Vec<PathBuf> },
    /// An accepted offer broke off.
    Failed(u64),
}

/// How a send ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendResult {
    Delivered,
    Declined,
    Failed,
}

pub struct Config {
    /// This device's name (the computer's name).
    pub name: String,
    /// Where received files go.
    pub save_dir: PathBuf,
    /// Taking offers (and being seen): Settings › Islet › Receive files on the network.
    pub receiving: bool,
    /// 0: no beacons (tests).
    pub beacon_port: u16,
    pub port: u16,
    /// Where beacons go besides 255.255.255.255: the broadcast address of each private network this device is on.
    pub broadcasts: Box<dyn Fn() -> Vec<Ipv4Addr> + Send + Sync>,
}

impl Config {
    pub fn new(name: String, save_dir: PathBuf) -> Config {
        Config { name, save_dir, receiving: true, beacon_port: proto::BEACON_PORT, port: proto::PORT, broadcasts: Box::new(Vec::new) }
    }
}

type OnEvent = Box<dyn Fn(Event) + Send + Sync>;

struct Inner {
    id: String,
    name: Mutex<String>,
    save_dir: Mutex<PathBuf>,
    receiving: AtomicBool,
    stop: AtomicBool,
    port: u16,
    beacon_port: u16,
    broadcasts: Box<dyn Fn() -> Vec<Ipv4Addr> + Send + Sync>,
    identity: tls::Identity,
    server: Arc<rustls::ServerConfig>,
    udp: Option<UdpSocket>,
    peers: Mutex<HashMap<String, (Peer, Instant)>>,
    waiting: AtomicUsize,
    answers: Mutex<HashMap<u64, Sender<bool>>>,
    next_offer: AtomicU64,
    /// (names being received, so two offers never pick the same free name)
    reserved: Mutex<Vec<PathBuf>>,
    on_event: OnEvent,
}

/// The running service; cheap to clone. Stops (and says bye) on [`Service::stop`].
#[derive(Clone)]
pub struct Service(Arc<Inner>);

impl Service {
    /// Starts listening and, when receiving, sending beacons. `on_event` is called from the service's threads.
    pub fn start(cfg: Config, on_event: impl Fn(Event) + Send + Sync + 'static) -> anyhow::Result<Service> {
        let identity = tls::Identity::new().context("cannot make the TLS certificate")?;
        let server = identity.server_config()?;
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, cfg.port)).or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))).context("cannot listen")?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let udp = if cfg.beacon_port == 0 {
            None
        } else {
            match beacon_socket(cfg.beacon_port) {
                Ok(s) => Some(s),
                Err(e) => {
                    log::warn!("islet lan: no beacons: {e:#}");
                    None
                }
            }
        };
        let mut idb = [0u8; 16];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut idb).map_err(|_| anyhow::anyhow!("no randomness"))?;
        let inner = Arc::new(Inner {
            id: idb.iter().map(|b| format!("{b:02x}")).collect(),
            name: Mutex::new(cfg.name),
            save_dir: Mutex::new(cfg.save_dir),
            receiving: AtomicBool::new(cfg.receiving),
            stop: AtomicBool::new(false),
            port,
            beacon_port: cfg.beacon_port,
            broadcasts: cfg.broadcasts,
            identity,
            server,
            udp,
            peers: Mutex::new(HashMap::new()),
            waiting: AtomicUsize::new(0),
            answers: Mutex::new(HashMap::new()),
            next_offer: AtomicU64::new(1),
            reserved: Mutex::new(Vec::new()),
            on_event: Box::new(on_event),
        });
        let me = Service(inner);
        {
            let me = me.clone();
            std::thread::Builder::new().name("islet-lan-accept".into()).spawn(move || me.accept_loop(listener))?;
        }
        if me.0.udp.is_some() {
            let a = me.clone();
            std::thread::Builder::new().name("islet-lan-beacon".into()).spawn(move || a.beacon_loop())?;
            let b = me.clone();
            std::thread::Builder::new().name("islet-lan-listen".into()).spawn(move || b.listen_loop())?;
        }
        log::info!("islet lan: on port {port}");
        Ok(me)
    }

    pub fn port(&self) -> u16 {
        self.0.port
    }

    pub fn cert_hash(&self) -> &str {
        &self.0.identity.hash
    }

    /// The devices seen now, by name.
    pub fn peers(&self) -> Vec<Peer> {
        let mut v: Vec<Peer> = self.0.peers.lock().unwrap().values().map(|(p, _)| p.clone()).collect();
        v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        v
    }

    pub fn set_name(&self, name: String) {
        *self.0.name.lock().unwrap() = name;
    }

    pub fn set_save_dir(&self, dir: PathBuf) {
        *self.0.save_dir.lock().unwrap() = dir;
    }

    /// Taking offers or not; off says bye to the others (they stop showing this device).
    pub fn set_receiving(&self, on: bool) {
        if self.0.receiving.swap(on, Ordering::SeqCst) && !on {
            self.broadcast(true);
        }
    }

    pub fn is_receiving(&self) -> bool {
        self.0.receiving.load(Ordering::SeqCst)
    }

    /// The answer to an offer (a no to one that is no longer waiting does nothing).
    pub fn answer(&self, offer: u64, accept: bool) {
        if let Some(tx) = self.0.answers.lock().unwrap().remove(&offer) {
            let _ = tx.send(accept);
        }
    }

    /// Stops: bye to the others, and no more offers.
    pub fn stop(&self) {
        if !self.0.stop.swap(true, Ordering::SeqCst) && self.is_receiving() {
            self.broadcast(true);
        }
        for (_, tx) in self.0.answers.lock().unwrap().drain() {
            let _ = tx.send(false);
        }
    }

    fn emit(&self, e: Event) {
        (self.0.on_event)(e);
    }

    // ---- beacons

    fn beacon(&self, bye: bool) -> Vec<u8> {
        let b = Beacon {
            app: proto::APP.into(),
            v: 1,
            id: self.0.id.clone(),
            name: self.0.name.lock().unwrap().clone(),
            port: self.0.port as i64,
            bye,
            cert: Some(self.0.identity.hash.clone()),
            avatar: None,
            device: Some(proto::DEVICE_PC.into()),
        };
        serde_json::to_vec(&b).unwrap_or_default()
    }

    fn broadcast(&self, bye: bool) {
        let Some(udp) = &self.0.udp else { return };
        let payload = self.beacon(bye);
        let mut targets = vec![Ipv4Addr::BROADCAST];
        for t in (self.0.broadcasts)() {
            if !targets.contains(&t) {
                targets.push(t);
            }
        }
        for t in targets {
            let _ = udp.send_to(&payload, SocketAddrV4::new(t, self.0.beacon_port));
        }
    }

    fn beacon_loop(&self) {
        while !self.0.stop.load(Ordering::SeqCst) {
            if self.is_receiving() {
                self.broadcast(false);
            }
            self.prune(Instant::now());
            let until = Instant::now() + BEACON_EVERY;
            while Instant::now() < until && !self.0.stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }

    fn listen_loop(&self) {
        let Some(udp) = &self.0.udp else { return };
        let mut buf = vec![0u8; 8192];
        while !self.0.stop.load(Ordering::SeqCst) {
            match udp.recv_from(&mut buf) {
                Ok((n, from)) => {
                    if let Some(b) = proto::parse_beacon(&buf[..n])
                        && b.id != self.0.id
                    {
                        self.seen(b, from.ip(), Instant::now());
                    }
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    }

    /// A beacon from `ip`: a new device, a known one still here (or changed name), or one saying bye.
    fn seen(&self, b: Beacon, ip: IpAddr, now: Instant) {
        let changed = {
            let mut peers = self.0.peers.lock().unwrap();
            let old = peers.get(&b.id).map(|(p, _)| p.clone());
            // (a beacon that moves a known device elsewhere or swaps its certificate is someone else's: ignored)
            if let Some(o) = &old
                && (o.addr.ip() != ip || o.cert != b.cert)
            {
                return;
            }
            if b.bye {
                peers.remove(&b.id).is_some()
            } else {
                let p = Peer {
                    id: b.id.clone(),
                    name: if b.name.is_empty() { ip.to_string() } else { b.name.clone() },
                    addr: SocketAddr::new(ip, b.port as u16),
                    cert: b.cert.clone(),
                    avatar: proto::avatar_id(b.avatar.as_deref()),
                    phone: b.device.as_deref().is_some_and(|d| d.eq_ignore_ascii_case(proto::DEVICE_PHONE)),
                };
                let changed = old.as_ref() != Some(&p);
                peers.insert(b.id, (p, now));
                changed
            }
        };
        if changed {
            self.emit(Event::Peers(self.peers()));
        }
    }

    fn prune(&self, now: Instant) {
        let gone = {
            let mut peers = self.0.peers.lock().unwrap();
            let before = peers.len();
            peers.retain(|_, (_, at)| now.duration_since(*at) <= PEER_TIMEOUT);
            before != peers.len()
        };
        if gone {
            self.emit(Event::Peers(self.peers()));
        }
    }

    // ---- receiving

    fn accept_loop(&self, listener: TcpListener) {
        while !self.0.stop.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((s, _)) => {
                    let me = self.clone();
                    let _ = std::thread::Builder::new().name("islet-lan-receive".into()).spawn(move || me.receive(s));
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(150)),
                Err(e) => {
                    log::warn!("islet lan: accept: {e}");
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        }
    }

    fn receive(&self, sock: TcpStream) {
        let busy = self.0.waiting.fetch_add(1, Ordering::SeqCst) + 1 > MAX_WAITING || !self.is_receiving();
        let mut offer_id = None;
        let r = self.receive_inner(sock, busy, &mut offer_id);
        self.0.waiting.fetch_sub(1, Ordering::SeqCst);
        if let Err(e) = r {
            log::warn!("islet lan: receive: {e:#}");
            if let Some(id) = offer_id {
                self.emit(Event::Failed(id));
            }
        }
    }

    fn receive_inner(&self, sock: TcpStream, busy: bool, accepted_id: &mut Option<u64>) -> anyhow::Result<()> {
        sock.set_nonblocking(false)?;
        sock.set_read_timeout(Some(IDLE))?;
        sock.set_write_timeout(Some(IDLE))?;
        let conn = rustls::ServerConnection::new(self.0.server.clone())?;
        let mut tls = rustls::StreamOwned::new(conn, sock);
        let Some(asked) = proto::parse_offer(&read_line(&mut tls)?) else { bail!("not an offer") };
        let mut accepted = false;
        let id = self.0.next_offer.fetch_add(1, Ordering::SeqCst);
        if !busy {
            let (tx, rx) = channel();
            self.0.answers.lock().unwrap().insert(id, tx);
            let total = asked.files.iter().map(|f| f.size).sum();
            let Asked { from, avatar, files, text } = asked.clone();
            let timeout = if text.is_some() { TEXT_TIMEOUT } else { OFFER_TIMEOUT };
            self.emit(Event::Offer(Offer { id, from, avatar, files, text, total }));
            let until = Instant::now() + timeout;
            let answer = loop {
                match rx.recv_timeout(Duration::from_millis(300)) {
                    Ok(a) => break Some(a),
                    Err(_) if Instant::now() >= until || self.0.stop.load(Ordering::SeqCst) => break None,
                    Err(_) => {}
                }
            };
            self.0.answers.lock().unwrap().remove(&id);
            match answer {
                Some(a) => accepted = a,
                None => self.emit(Event::Expired(id)),
            }
        }
        write_line(&mut tls, &OkMsg { ok: accepted })?;
        if !accepted {
            close_tls!(tls);
            return Ok(());
        }
        *accepted_id = Some(id);
        let saved = self.receive_files(&mut tls, id, &asked.files)?;
        write_line(&mut tls, &OkMsg { ok: true })?;
        close_tls!(tls);
        self.emit(Event::Received { id, paths: saved });
        Ok(())
    }

    /// A free path for `name` in the folder: neither it nor its `.part` exists, and no other offer has it.
    fn reserve(&self, dir: &Path, name: &str) -> PathBuf {
        let mut reserved = self.0.reserved.lock().unwrap();
        for n in 0..10_000 {
            let p = dir.join(proto::numbered(name, n));
            if !p.exists() && !part_of(&p).exists() && !reserved.contains(&p) {
                reserved.push(p.clone());
                return p;
            }
        }
        let p = dir.join(format!("{}-{name}", std::process::id()));
        reserved.push(p.clone());
        p
    }

    fn release(&self, p: &Path) {
        self.0.reserved.lock().unwrap().retain(|x| x != p);
    }

    fn receive_files(&self, input: &mut impl Read, id: u64, files: &[FileEntry]) -> anyhow::Result<Vec<PathBuf>> {
        let dir = self.0.save_dir.lock().unwrap().clone();
        std::fs::create_dir_all(&dir).with_context(|| format!("cannot make {}", dir.display()))?;
        let total: u64 = files.iter().map(|f| f.size).sum();
        let mut done = 0u64;
        let mut last = Instant::now();
        let mut saved = Vec::new();
        let mut buf = vec![0u8; CHUNK];
        for f in files {
            let target = self.reserve(&dir, &f.name);
            let part = part_of(&target);
            let r = (|| -> anyhow::Result<()> {
                let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&part).with_context(|| format!("cannot write {}", part.display()))?;
                let mut left = f.size;
                while left > 0 {
                    if self.0.stop.load(Ordering::SeqCst) {
                        bail!("stopped");
                    }
                    let n = input.read(&mut buf[..(left.min(CHUNK as u64) as usize)])?;
                    if n == 0 {
                        bail!("the sender stopped");
                    }
                    out.write_all(&buf[..n])?;
                    left -= n as u64;
                    done += n as u64;
                    if last.elapsed() >= Duration::from_millis(120) {
                        last = Instant::now();
                        self.emit(Event::Progress { id, done, total });
                    }
                }
                out.flush()?;
                drop(out);
                std::fs::rename(&part, &target)?;
                mark_of_the_web(&target);
                Ok(())
            })();
            self.release(&target);
            if let Err(e) = r {
                let _ = std::fs::remove_file(&part);
                return Err(e);
            }
            saved.push(target);
        }
        self.emit(Event::Progress { id, done: total, total });
        Ok(saved)
    }

    // ---- sending

    fn connect(&self, peer: &Peer) -> anyhow::Result<rustls::StreamOwned<rustls::ClientConnection, TcpStream>> {
        let sock = TcpStream::connect_timeout(&peer.addr, Duration::from_secs(5)).with_context(|| format!("cannot reach {}", peer.addr))?;
        sock.set_read_timeout(Some(IDLE))?;
        sock.set_write_timeout(Some(IDLE))?;
        sock.set_nodelay(true).ok();
        let conn = rustls::ClientConnection::new(tls::client_config(peer.cert.as_deref())?, tls::server_name())?;
        Ok(rustls::StreamOwned::new(conn, sock))
    }

    /// Sends files (blocking). `progress(sent, total)`; `cancel` stops it between chunks.
    pub fn send(&self, peer: &Peer, paths: &[PathBuf], progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> SendResult {
        match self.send_inner(peer, paths, progress, cancel) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("islet lan: send to {}: {e:#}", peer.name);
                SendResult::Failed
            }
        }
    }

    fn send_inner(&self, peer: &Peer, paths: &[PathBuf], progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> anyhow::Result<SendResult> {
        if paths.is_empty() || paths.len() > proto::MAX_FILES {
            return Ok(SendResult::Failed);
        }
        let mut files = Vec::new();
        for p in paths {
            let meta = std::fs::metadata(p)?;
            if !meta.is_file() || meta.len() > proto::MAX_SIZE {
                return Ok(SendResult::Failed);
            }
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            files.push(WireFile { name, size: meta.len() as i64 });
        }
        let total: u64 = files.iter().map(|f| f.size as u64).sum();
        let mut tls = self.connect(peer)?;
        let name = self.0.name.lock().unwrap().clone();
        write_line(&mut tls, &OfferMsg { v: 1, name, files: Some(files.iter().cloned().map(Some).collect()), avatar: None, text: None })?;
        tls.sock.set_read_timeout(Some(OFFER_TIMEOUT + IDLE))?;
        if !proto::read_ok(&read_line(&mut tls)?) {
            return Ok(SendResult::Declined);
        }
        tls.sock.set_read_timeout(Some(IDLE))?;
        let mut sent = 0u64;
        progress(0, total);
        let mut buf = vec![0u8; CHUNK];
        for (p, f) in paths.iter().zip(&files) {
            let mut input = std::fs::File::open(p)?;
            let mut left = f.size as u64;
            while left > 0 {
                if cancel.load(Ordering::SeqCst) || self.0.stop.load(Ordering::SeqCst) {
                    return Ok(SendResult::Failed);
                }
                let n = input.read(&mut buf[..(left.min(CHUNK as u64) as usize)])?;
                if n == 0 {
                    bail!("{} got shorter", p.display());
                }
                tls.write_all(&buf[..n])?;
                left -= n as u64;
                sent += n as u64;
                progress(sent, total);
            }
        }
        tls.flush()?;
        let ok = proto::read_ok(&read_line(&mut tls)?);
        close_tls!(tls);
        Ok(if ok { SendResult::Delivered } else { SendResult::Failed })
    }

    /// Sends a text (blocking): the other side shows it and copies it when taken.
    pub fn send_text(&self, peer: &Peer, text: &str) -> SendResult {
        let n = text.encode_utf16().count();
        if n == 0 || n > proto::MAX_TEXT {
            return SendResult::Failed;
        }
        let r = (|| -> anyhow::Result<SendResult> {
            let mut tls = self.connect(peer)?;
            let name = self.0.name.lock().unwrap().clone();
            write_line(&mut tls, &OfferMsg { v: 1, name, files: Some(Vec::new()), avatar: None, text: Some(text.to_string()) })?;
            tls.sock.set_read_timeout(Some(TEXT_TIMEOUT + IDLE))?;
            if !proto::read_ok(&read_line(&mut tls)?) {
                return Ok(SendResult::Declined);
            }
            tls.sock.set_read_timeout(Some(IDLE))?;
            let ok = proto::read_ok(&read_line(&mut tls)?);
            close_tls!(tls);
            Ok(if ok { SendResult::Delivered } else { SendResult::Failed })
        })();
        r.unwrap_or_else(|e| {
            log::warn!("islet lan: text to {}: {e:#}", peer.name);
            SendResult::Failed
        })
    }
}

fn part_of(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

fn beacon_socket(port: u16) -> anyhow::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // (the Islet app on the same PC listens on the same port)
    s.set_reuse_address(true)?;
    s.set_broadcast(true)?;
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into()).with_context(|| format!("cannot listen on UDP {port}"))?;
    let udp: UdpSocket = s.into();
    udp.set_read_timeout(Some(Duration::from_millis(500)))?;
    Ok(udp)
}

fn write_line<T: serde::Serialize>(w: &mut impl Write, msg: &T) -> anyhow::Result<()> {
    w.write_all(&proto::line(msg))?;
    w.flush()?;
    Ok(())
}

/// One JSON line (without its newline), byte by byte so nothing after it is read.
fn read_line(r: &mut impl Read) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut one = [0u8; 1];
    loop {
        if r.read(&mut one)? == 0 {
            bail!("the other side closed");
        }
        if one[0] == b'\n' {
            return Ok(out);
        }
        if out.len() >= proto::MAX_LINE {
            bail!("line too long");
        }
        out.push(one[0]);
    }
}


/// Marks a received file as coming from another computer (Windows asks before running it), as Islet did.
fn mark_of_the_web(p: &Path) {
    if cfg!(windows) {
        let mut s = p.as_os_str().to_owned();
        s.push(":Zone.Identifier");
        let _ = std::fs::write(PathBuf::from(s), "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
}

#[cfg(test)]
mod tests;
