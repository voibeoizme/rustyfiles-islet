use super::*;

fn service(dir: &Path, receiving: bool, events: Sender<Event>) -> Service {
    let mut cfg = Config::new("Test PC".into(), dir.to_path_buf());
    cfg.receiving = receiving;
    cfg.beacon_port = 0;
    cfg.port = 0;
    let events = Mutex::new(events);
    Service::start(cfg, move |e| {
        let _ = events.lock().unwrap().send(e);
    })
    .unwrap()
}

fn peer_of(s: &Service) -> Peer {
    Peer { id: "x".into(), name: "them".into(), addr: SocketAddr::from((Ipv4Addr::LOCALHOST, s.port())), cert: Some(s.cert_hash().to_lowercase()), avatar: None, phone: false }
}

/// Answers each offer that comes in with `accept`, and passes every event on.
fn answering(s: Service, rx: std::sync::mpsc::Receiver<Event>, accept: bool) -> std::sync::mpsc::Receiver<Event> {
    let (tx, out) = channel();
    std::thread::spawn(move || {
        for e in rx {
            if let Event::Offer(o) = &e {
                s.answer(o.id, accept);
            }
            if tx.send(e).is_err() {
                break;
            }
        }
    });
    out
}

#[test]
fn files_go_over_tls_and_land_under_free_names() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    std::fs::write(dst.path().join("a.txt"), b"old").unwrap();
    let a = src.path().join("a.txt");
    let b = src.path().join("big.bin");
    std::fs::write(&a, b"hello").unwrap();
    let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&b, &big).unwrap();
    let empty = src.path().join("empty");
    std::fs::write(&empty, b"").unwrap();

    let (tx, rx) = channel();
    let receiver = service(dst.path(), true, tx);
    let events = answering(receiver.clone(), rx, true);
    let (stx, _srx) = channel();
    let sender = service(src.path(), false, stx);

    let mut last = (0, 0);
    let r = sender.send(&peer_of(&receiver), &[a, b, empty], &mut |d, t| last = (d, t), &AtomicBool::new(false));
    assert_eq!(r, SendResult::Delivered);
    assert_eq!(last, (300_005, 300_005));
    let mut offer = None;
    let mut paths = None;
    while paths.is_none() {
        match events.recv_timeout(Duration::from_secs(10)).unwrap() {
            Event::Offer(o) => offer = Some(o),
            Event::Received { paths: p, .. } => paths = Some(p),
            _ => {}
        }
    }
    let o = offer.unwrap();
    assert_eq!((o.from.as_str(), o.files.len(), o.total), ("Test PC", 3, 300_005));
    let p = paths.unwrap();
    assert_eq!(p[0], dst.path().join("a (1).txt"));
    assert_eq!(std::fs::read(&p[0]).unwrap(), b"hello");
    assert_eq!(std::fs::read(&p[1]).unwrap(), big);
    assert_eq!(std::fs::read(&p[2]).unwrap(), b"");
    assert!(std::fs::read_dir(dst.path()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".part")));
    receiver.stop();
    sender.stop();
}

#[test]
fn a_no_and_a_text_and_a_wrong_certificate() {
    let dst = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let f = src.path().join("x");
    std::fs::write(&f, b"x").unwrap();

    let (tx, rx) = channel();
    let receiver = service(dst.path(), true, tx);
    let _events = answering(receiver.clone(), rx, false);
    let (stx, _srx) = channel();
    let sender = service(src.path(), false, stx);
    assert_eq!(sender.send(&peer_of(&receiver), &[f.clone()], &mut |_, _| {}, &AtomicBool::new(false)), SendResult::Declined);
    assert_eq!(std::fs::read_dir(dst.path()).unwrap().count(), 0);

    // pinned to another certificate: the handshake fails, nothing is offered
    let mut wrong = peer_of(&receiver);
    wrong.cert = Some("00".repeat(32));
    assert_eq!(sender.send(&wrong, &[f.clone()], &mut |_, _| {}, &AtomicBool::new(false)), SendResult::Failed);

    // not taking files: a no straight away
    receiver.set_receiving(false);
    assert_eq!(sender.send_text(&peer_of(&receiver), "hi"), SendResult::Declined);

    let (tx2, rx2) = channel();
    let r2 = service(dst.path(), true, tx2);
    let events = answering(r2.clone(), rx2, true);
    assert_eq!(sender.send_text(&peer_of(&r2), "xin chào"), SendResult::Delivered);
    let text = loop {
        if let Event::Offer(o) = events.recv_timeout(Duration::from_secs(10)).unwrap() {
            break o.text;
        }
    };
    assert_eq!(text.as_deref(), Some("xin chào"));
    for s in [receiver, r2, sender] {
        s.stop();
    }
}

#[test]
fn beacons_keep_the_device_list() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = channel();
    let s = service(dir.path(), true, tx);
    let ip: IpAddr = Ipv4Addr::new(192, 168, 1, 5).into();
    let b = |name: &str, bye: bool, cert: &str| Beacon { app: proto::APP.into(), v: 1, id: "p1".into(), name: name.into(), port: 47294, bye, cert: Some(cert.into()), avatar: None, device: Some("phone".into()) };
    let t0 = Instant::now();
    s.seen(b("Phone", false, "AA"), ip, t0);
    assert!(matches!(rx.try_recv(), Ok(Event::Peers(p)) if p.len() == 1 && p[0].phone && p[0].addr.port() == 47294));
    // the same again: no change
    s.seen(b("Phone", false, "AA"), ip, t0);
    assert!(rx.try_recv().is_err());
    // another certificate or address for that id: ignored
    s.seen(b("Evil", false, "BB"), ip, t0);
    s.seen(b("Evil", false, "AA"), Ipv4Addr::new(192, 168, 1, 6).into(), t0);
    assert_eq!(s.peers()[0].name, "Phone");
    s.prune(t0 + Duration::from_secs(5));
    assert_eq!(s.peers().len(), 1);
    s.prune(t0 + Duration::from_secs(8));
    assert!(s.peers().is_empty());
    s.seen(b("Phone", false, "AA"), ip, t0);
    s.seen(b("Phone", true, "AA"), ip, t0);
    assert!(s.peers().is_empty());
    s.stop();
}
