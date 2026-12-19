//! Lightweight standalone `rf-nearby` service wrapper for Islet Next.

use std::path::PathBuf;
use std::sync::Arc;

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use rf_islet::host::NearbyNews;
use rf_islet::t;
use rf_islet::ui::theme::WindowPalette;
use rf_nearby::{Config, Nearby, NearbyListener, NetStatus, Offer, Peer, SpeedResult, TransferResult, Visibility};

use crate::config::StandaloneSettings;

enum Ev {
    Peers(Vec<Peer>),
    Offer(Offer),
    Receiving(Offer),
    Progress(u64, u64, u64),
    Finished(u64, TransferResult),
    Code(String, String),
    Paired,
    Visibility,
    Status(NetStatus),
    Speed,
}

struct Listener(mpsc::UnboundedSender<Ev>);

impl NearbyListener for Listener {
    fn peers_changed(&self, peers: Vec<Peer>) {
        let _ = self.0.unbounded_send(Ev::Peers(peers));
    }
    fn offer(&self, offer: Offer) {
        let _ = self.0.unbounded_send(Ev::Offer(offer));
    }
    fn receiving(&self, offer: Offer) {
        let _ = self.0.unbounded_send(Ev::Receiving(offer));
    }
    fn progress(&self, transfer: u64, done: u64, total: u64) {
        let _ = self.0.unbounded_send(Ev::Progress(transfer, done, total));
    }
    fn finished(&self, transfer: u64, result: TransferResult) {
        let _ = self.0.unbounded_send(Ev::Finished(transfer, result));
    }
    fn pairing_code(&self, peer: String, code: String) {
        let _ = self.0.unbounded_send(Ev::Code(peer, code));
    }
    fn paired(&self, _peer: String, _ok: bool) {
        let _ = self.0.unbounded_send(Ev::Paired);
    }
    fn speed_measured(&self, _peer: String, _result: SpeedResult) {
        let _ = self.0.unbounded_send(Ev::Speed);
    }
    fn visibility_changed(&self, _visibility: Visibility) {
        let _ = self.0.unbounded_send(Ev::Visibility);
    }
    fn status(&self, status: NetStatus) {
        let _ = self.0.unbounded_send(Ev::Status(status));
    }
}

#[derive(Clone, PartialEq)]
struct Started {
    name: String,
    inbox: String,
    auto_accept_trusted: bool,
}

#[derive(Default)]
pub struct StandaloneNearby {
    nearby: Option<Arc<Nearby>>,
    started: Option<Started>,
    peers: Vec<Peer>,
    events: Option<mpsc::UnboundedSender<Ev>>,
    watch: Option<Box<dyn Fn(NearbyNews, &mut App) + 'static>>,
    pair_win: Option<WindowHandle<PairView>>,
}

impl Global for StandaloneNearby {}

fn device_name(s: &StandaloneSettings) -> String {
    let custom = s.nearby_name.trim();
    if !custom.is_empty() {
        return custom.to_string();
    }
    let alt = s.islet.device_name.trim();
    if !alt.is_empty() {
        return alt.to_string();
    }
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into())
}

fn inbox_dir() -> PathBuf {
    dirs::download_dir().or_else(|| dirs::home_dir().map(|h| h.join("Downloads"))).unwrap_or_default()
}

pub fn start(watch: Box<dyn Fn(NearbyNews, &mut App) + 'static>, cx: &mut App) {
    let (tx, mut rx) = mpsc::unbounded::<Ev>();
    cx.set_global(StandaloneNearby { events: Some(tx), watch: Some(watch), ..Default::default() });
    cx.spawn(async move |cx| {
        while let Some(ev) = rx.next().await {
            cx.update(|cx| on_event(ev, cx));
        }
    })
    .detach();
    apply(cx);
}

pub fn apply(cx: &mut App) {
    if cx.try_global::<StandaloneNearby>().is_none() {
        return;
    }
    let s = cx.global::<StandaloneSettings>().clone();
    let want = s.nearby_enabled.then(|| Started {
        name: device_name(&s),
        inbox: inbox_dir().to_string_lossy().into_owned(),
        auto_accept_trusted: s.nearby_auto_accept_trusted,
    });
    if cx.global::<StandaloneNearby>().started != want {
        stop_inner(cx);
        if let Some(w) = want {
            start_inner(w, cx);
        }
    }
    if let Some(n) = cx.global::<StandaloneNearby>().nearby.clone()
        && n.visibility() != Visibility::Everyone
    {
        n.set_visibility(Visibility::Everyone);
    }
}

fn start_inner(w: Started, cx: &mut App) {
    let Some(tx) = cx.global::<StandaloneNearby>().events.clone() else { return };
    let Some(dir) = crate::config::app_dir().map(|d| d.join("nearby")) else { return };
    let config = Config {
        name: w.name.clone(),
        os: "windows".into(),
        state_dir: dir.to_string_lossy().into_owned(),
        inbox: w.inbox.clone(),
        auto_accept_trusted: w.auto_accept_trusted,
        port: 0,
        discovery: true,
        everyone_minutes: 0,
        local_only: false,
    };
    let state = cx.global_mut::<StandaloneNearby>();
    state.started = Some(w);
    match Nearby::start(config, Arc::new(Listener(tx))) {
        Ok(n) => {
            n.set_visibility(Visibility::Everyone);
            state.nearby = Some(n);
        }
        Err(e) => log::warn!("islet-next nearby: cannot start: {e}"),
    }
}

fn stop_inner(cx: &mut App) {
    let state = cx.global_mut::<StandaloneNearby>();
    state.started = None;
    state.peers.clear();
    let pair = state.pair_win.take();
    if let Some(n) = state.nearby.take() {
        std::thread::spawn(move || n.stop());
    }
    if let Some(w) = pair {
        let _ = w.update(cx, |_, window, _| window.remove_window());
    }
}

fn emit(news: NearbyNews, cx: &mut App) {
    let watch = cx.global_mut::<StandaloneNearby>().watch.take();
    if let Some(ref f) = watch {
        f(news, cx);
    }
    if cx.has_global::<StandaloneNearby>() {
        cx.global_mut::<StandaloneNearby>().watch = watch;
    }
}

fn on_event(ev: Ev, cx: &mut App) {
    if !cx.has_global::<StandaloneNearby>() {
        return;
    }
    match ev {
        Ev::Peers(peers) => {
            cx.global_mut::<StandaloneNearby>().peers = peers;
            emit(NearbyNews::Peers, cx);
        }
        Ev::Offer(offer) => emit(NearbyNews::Offer(offer), cx),
        Ev::Receiving(offer) => emit(NearbyNews::Receiving(offer), cx),
        Ev::Progress(transfer, done, total) => emit(NearbyNews::Progress { transfer, done, total }, cx),
        Ev::Finished(transfer, result) => emit(NearbyNews::Finished { transfer, result }, cx),
        Ev::Code(peer, code) => show_pairing(peer, code, cx),
        Ev::Paired => {
            if let Some(w) = cx.global_mut::<StandaloneNearby>().pair_win.take() {
                let _ = w.update(cx, |_, window, _| window.remove_window());
            }
        }
        Ev::Status(NetStatus::DiscoveryUnavailable { reason }) => {
            log::warn!("islet-next nearby: discovery unavailable: {reason}");
        }
        Ev::Status(NetStatus::Ready) | Ev::Visibility | Ev::Speed => {}
    }
}

pub fn peers(cx: &App) -> Vec<Peer> {
    cx.try_global::<StandaloneNearby>().map(|s| s.peers.clone()).unwrap_or_default()
}

pub fn send(peer_id: &str, paths: &[PathBuf], cx: &mut App) -> Result<u64, String> {
    let Some(n) = cx.try_global::<StandaloneNearby>().and_then(|s| s.nearby.clone()) else {
        return Err(t!("Transfer interrupted.").into());
    };
    let list: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    n.send(peer_id.to_string(), list).map_err(|e| format!("{e}"))
}

pub fn pair(peer_id: &str, cx: &mut App) {
    if let Some(n) = cx.try_global::<StandaloneNearby>().and_then(|s| s.nearby.clone())
        && let Err(e) = n.pair(peer_id.to_string())
    {
        log::warn!("islet-next nearby: cannot pair: {e}");
    }
}

pub fn answer(offer: &Offer, accept: bool, cx: &mut App) {
    let Some(n) = cx.try_global::<StandaloneNearby>().and_then(|s| s.nearby.clone()) else { return };
    if accept {
        n.accept(offer.id, inbox_dir().to_string_lossy().into_owned());
    } else {
        n.reject(offer.id);
    }
}

pub fn cancel(transfer: u64, cx: &App) {
    if let Some(n) = cx.try_global::<StandaloneNearby>().and_then(|s| s.nearby.clone()) {
        n.cancel(transfer);
    }
}

pub fn why(result: &TransferResult) -> String {
    result.error.clone().unwrap_or_default()
}

struct PairView {
    peer_id: String,
    peer_name: String,
    code: String,
}

impl PairView {
    fn respond(&mut self, ok: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(n) = cx.try_global::<StandaloneNearby>().and_then(|s| s.nearby.clone()) {
            n.confirm_pairing(self.peer_id.clone(), ok);
        }
        if cx.has_global::<StandaloneNearby>() {
            cx.global_mut::<StandaloneNearby>().pair_win = None;
        }
        window.remove_window();
    }
}

impl Render for PairView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::config::apply_window_material(window, cx);
        let p = WindowPalette::for_window(window);
        let spaced = if self.code.len() == 6 {
            format!("{} {}", &self.code[..3], &self.code[3..])
        } else {
            self.code.clone()
        };
        v_flex()
            .size_full()
            .p(px(18.))
            .gap(px(12.))
            .bg(p.window_bg)
            .text_color(p.text)
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(format!("{}: {}", t!("Pair"), self.peer_name)))
            .child(div().text_xl().font_weight(FontWeight::BOLD).child(spaced))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("pair-reject")
                            .px(px(12.))
                            .py(px(6.))
                            .rounded(rf_islet::ui::theme::RADIUS_SM)
                            .bg(p.hover)
                            .cursor_pointer()
                            .text_xs()
                            .child(t!("Cancel"))
                            .on_click(cx.listener(|me, _, window, cx| me.respond(false, window, cx))),
                    )
                    .child(
                        div()
                            .id("pair-confirm")
                            .px(px(12.))
                            .py(px(6.))
                            .rounded(rf_islet::ui::theme::RADIUS_SM)
                            .bg(p.accent)
                            .text_color(p.accent_text)
                            .cursor_pointer()
                            .text_xs()
                            .child(t!("Pair"))
                            .on_click(cx.listener(|me, _, window, cx| me.respond(true, window, cx))),
                    ),
            )
    }
}

fn show_pairing(peer_id: String, code: String, cx: &mut App) {
    if let Some(old) = cx.global_mut::<StandaloneNearby>().pair_win.take() {
        let _ = old.update(cx, |_, window, _| window.remove_window());
    }
    let peer_name = cx
        .global::<StandaloneNearby>()
        .peers
        .iter()
        .find(|p| p.id == peer_id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| peer_id.clone());
    let (w, h) = (px(340.), px(160.));
    let bounds = match cx.primary_display().map(|d| d.bounds()) {
        Some(d) => Bounds::new(point(d.origin.x + (d.size.width - w) / 2., d.origin.y + (d.size.height - h) / 2.), size(w, h)),
        None => Bounds::new(point(px(120.), px(120.)), size(w, h)),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some("Islet Next".into()), appears_transparent: true, ..Default::default() }),
        is_resizable: false,
        is_minimizable: false,
        window_background: rf_islet::ui::theme::cleartype_material(WindowBackgroundAppearance::MicaBackdrop),
        ..Default::default()
    };
    if let Ok((handle, _)) = rf_islet::ui::open_root_window_now(opts, cx, move |_, cx| {
        cx.new(|_| PairView { peer_id, peer_name, code })
    }) {
        if let Some(typed) = handle.downcast::<PairView>() {
            cx.global_mut::<StandaloneNearby>().pair_win = Some(typed);
        }
        rf_islet::ui::raise(handle, cx);
    }
}
