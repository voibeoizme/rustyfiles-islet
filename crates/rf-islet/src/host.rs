//! Host abstraction implemented by `rf-app` (Rustyfiles + Islet) and `islet-next` (standalone Islet Next).

use std::path::{Path, PathBuf};

use gpui_kit::App;

use crate::settings::IsletSettings;

/// Snapshot of host-provided settings that Islet observes on startup and reload.
#[derive(Clone, Debug)]
pub struct HostSettings {
    pub islet: IsletSettings,
    pub weather_city: String,
    pub weather_location: bool,
    pub plain_glass: bool,
}

/// Labels for the island's notification-area icon when the island owns the tray.
#[derive(Clone, Debug)]
pub struct TraySpec {
    pub tooltip: String,
    pub open: String,
    pub settings: String,
    pub quit: String,
}

/// Events forwarded from the host's `rf-nearby` service to the island.
#[derive(Clone, Debug)]
pub enum NearbyNews {
    Peers,
    Offer(rf_nearby::Offer),
    Receiving(rf_nearby::Offer),
    Progress { transfer: u64, done: u64, total: u64 },
    Finished { transfer: u64, result: rf_nearby::TransferResult },
}

/// Optional JSON-RPC download watcher bridge (HyperDownload / aria2).
pub trait DownloadsBridge: Send + Sync {
    fn call(&self, method: &str, params: Vec<serde_json::Value>) -> Result<serde_json::Value, String>;
}

/// What the island asks its host application to perform.
pub trait Host: Send + Sync {
    fn initial_settings(&self, cx: &App) -> HostSettings;
    fn reload_settings(&self) -> HostSettings;
    fn after_reload(&self, _fresh: &HostSettings, _cx: &mut App) {}
    fn animations(&self) -> bool;
    fn build_sign(&self) -> Option<String>;
    fn pipe_app(&self) -> &'static str;

    fn tray_spec(&self) -> TraySpec;
    fn host_has_tray(&self) -> bool;
    fn on_tray_open(&self);
    fn open_settings(&self);
    fn open_weather_settings(&self);
    fn on_tray_quit(&self);

    fn reveal_file(&self, path: PathBuf);
    fn open_tools(&self, tool: Option<rf_tools::Tool>, files: Vec<PathBuf>, cx: &mut App);
    fn snip_command(&self, out_file: &Path) -> Option<std::process::Command> {
        let mut cmd = std::process::Command::new(std::env::current_exe().ok()?);
        cmd.arg(SNIP_ARG).arg(format!("{SNIP_OUT}{}", out_file.display()));
        Some(cmd)
    }

    fn downloads_bridge(&self) -> Option<Box<dyn DownloadsBridge>> {
        None
    }

    fn nearby_start(&self, _watch: Box<dyn Fn(NearbyNews, &mut App) + 'static>, _cx: &mut App) {}
    fn nearby_peers(&self, _cx: &App) -> Vec<rf_nearby::Peer> {
        Vec::new()
    }
    fn nearby_send(&self, _peer_id: &str, _paths: &[PathBuf], _cx: &mut App) -> Result<u64, String> {
        Err("unavailable".into())
    }
    fn nearby_pair(&self, _peer_id: &str, _cx: &mut App) {}
    fn nearby_answer(&self, _offer: &rf_nearby::Offer, _accept: bool, _cx: &mut App) {}
    fn nearby_cancel(&self, _transfer: u64, _cx: &App) {}
    fn nearby_why(&self, result: &rf_nearby::TransferResult) -> String {
        result.error.clone().unwrap_or_default()
    }
}

pub const SNIP_ARG: &str = "--snip";
const SNIP_OUT: &str = "--snip-out=";

pub fn snip_output() -> Option<PathBuf> {
    std::env::args().skip(1).find_map(|a| a.strip_prefix(SNIP_OUT).map(PathBuf::from))
}
