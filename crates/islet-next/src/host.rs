//! `rf_islet::host::Host` implementation for standalone Islet Next (`islet.exe`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use futures::channel::mpsc::UnboundedSender;
use gpui_kit::App;
use rf_islet::host::{DownloadsBridge, Host, HostSettings, NearbyNews, TraySpec};
use rf_islet::pipe::STANDALONE_APP;
use rf_islet::t;

use crate::config::StandaloneSettings;

#[derive(Clone, Debug)]
pub enum UiAction {
    OpenTools(Vec<PathBuf>),
    OpenSettings,
    OpenWeatherSettings,
}

pub fn reveal_in_explorer(path: PathBuf) {
    std::thread::spawn(move || {
        let p = path.display().to_string();
        rf_win::look::win::allow_any_foreground();
        if let Err(e) = std::process::Command::new("explorer.exe").arg(format!("/select,{p}")).spawn() {
            log::warn!("islet-next: cannot show {p}: {e}");
        }
    });
}

pub struct StandaloneHost {
    ui_tx: UnboundedSender<UiAction>,
    reloaded: Mutex<Option<StandaloneSettings>>,
}

impl StandaloneHost {
    pub fn new(ui_tx: UnboundedSender<UiAction>) -> Self {
        Self { ui_tx, reloaded: Mutex::new(None) }
    }
}

impl Host for StandaloneHost {
    fn initial_settings(&self, cx: &App) -> HostSettings {
        let s = cx.try_global::<StandaloneSettings>().cloned().unwrap_or_else(StandaloneSettings::load);
        s.apply_runtime();
        s.to_host_settings()
    }

    fn reload_settings(&self) -> HostSettings {
        let fresh = StandaloneSettings::load();
        let out = fresh.to_host_settings();
        if let Ok(mut slot) = self.reloaded.lock() {
            *slot = Some(fresh);
        }
        out
    }

    fn after_reload(&self, _fresh: &HostSettings, cx: &mut App) {
        let loaded = self.reloaded.lock().ok().and_then(|mut s| s.take()).unwrap_or_else(StandaloneSettings::load);
        loaded.apply_runtime();
        cx.set_global(loaded);
        crate::config::apply_component_theme(cx);
        crate::nearby::apply(cx);
        cx.refresh_windows();
    }

    fn animations(&self) -> bool {
        rf_win::sysparams::client_area_animation()
    }

    fn build_sign(&self) -> Option<String> {
        Some(format!("{STANDALONE_APP}-{}", rf_islet::VERSION))
    }

    fn pipe_app(&self) -> &'static str {
        STANDALONE_APP
    }

    fn tray_spec(&self) -> TraySpec {
        TraySpec {
            tooltip: "Islet Next".into(),
            open: t!("Tools").into(),
            settings: t!("Islet settings").into(),
            quit: t!("Exit").into(),
        }
    }

    fn host_has_tray(&self) -> bool {
        false
    }

    fn on_tray_open(&self) {
        let _ = self.ui_tx.unbounded_send(UiAction::OpenTools(Vec::new()));
    }

    fn open_settings(&self) {
        let _ = self.ui_tx.unbounded_send(UiAction::OpenSettings);
    }

    fn open_weather_settings(&self) {
        let _ = self.ui_tx.unbounded_send(UiAction::OpenWeatherSettings);
    }

    fn on_tray_quit(&self) {
        std::thread::spawn(|| {
            let _ = rf_win::single_instance::send_to(STANDALONE_APP, "stop");
        });
    }

    fn reveal_file(&self, path: PathBuf) {
        reveal_in_explorer(path);
    }

    fn open_tools(&self, tool: Option<rf_tools::Tool>, files: Vec<PathBuf>, cx: &mut App) {
        rf_islet::tools_window::open_standalone(tool, files, cx);
    }

    fn snip_command(&self, out_file: &Path) -> Option<std::process::Command> {
        let exe = std::env::current_exe().ok()?;
        let mut cmd = std::process::Command::new(exe);
        cmd.arg(crate::snip::ARG);
        cmd.arg(format!("{}{}", crate::snip::OUT_ARG, out_file.display()));
        Some(cmd)
    }

    fn downloads_bridge(&self) -> Option<Box<dyn DownloadsBridge>> {
        None
    }

    fn nearby_start(&self, watch: Box<dyn Fn(NearbyNews, &mut App) + 'static>, cx: &mut App) {
        crate::nearby::start(watch, cx);
    }

    fn nearby_peers(&self, cx: &App) -> Vec<rf_nearby::Peer> {
        crate::nearby::peers(cx)
    }

    fn nearby_send(&self, peer_id: &str, paths: &[PathBuf], cx: &mut App) -> Result<u64, String> {
        crate::nearby::send(peer_id, paths, cx)
    }

    fn nearby_pair(&self, peer_id: &str, cx: &mut App) {
        crate::nearby::pair(peer_id, cx);
    }

    fn nearby_answer(&self, offer: &rf_nearby::Offer, accept: bool, cx: &mut App) {
        crate::nearby::answer(offer, accept, cx);
    }

    fn nearby_cancel(&self, transfer: u64, cx: &App) {
        crate::nearby::cancel(transfer, cx);
    }

    fn nearby_why(&self, result: &rf_nearby::TransferResult) -> String {
        crate::nearby::why(result)
    }
}
