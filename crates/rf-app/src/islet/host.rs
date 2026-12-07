//! `rf_islet::host::Host` implementation for Rustyfiles + Islet (`rf-app`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gpui_kit::App;
use rf_islet::host::{DownloadsBridge, Host, HostSettings, NearbyNews, TraySpec};

use super::control;
use crate::settings::Settings;
use crate::t;

struct HyperDownloadsRpc(crate::hyperdownload::Rpc);

impl DownloadsBridge for HyperDownloadsRpc {
    fn call(&self, method: &str, params: Vec<serde_json::Value>) -> Result<serde_json::Value, String> {
        self.0.call(method, params)
    }
}

#[derive(Default)]
pub(crate) struct RustyfilesHost {
    reloaded: Mutex<Option<Settings>>,
}

fn snapshot(s: &Settings) -> HostSettings {
    HostSettings {
        islet: s.islet.clone(),
        weather_city: s.dock_weather_city.clone(),
        weather_location: s.dock_weather_location,
        plain_glass: s.dock_opaque || s.dock_performance,
    }
}

pub(crate) fn show_in_rustyfiles(path: PathBuf) {
    std::thread::spawn(move || {
        let p = path.display().to_string();
        rf_win::look::win::allow_any_foreground();
        if rf_win::single_instance::send_to(&rf_win::single_instance::instance_name(), &format!("{}{p}", crate::workspace::SELECT_PREFIX)) {
            return;
        }
        if let Ok(exe) = std::env::current_exe()
            && let Err(e) = std::process::Command::new(exe).arg(format!("/select,{p}")).spawn()
        {
            log::warn!("islet: cannot show {p}: {e}");
        }
    });
}

impl Host for RustyfilesHost {
    fn initial_settings(&self, cx: &App) -> HostSettings {
        let all = cx.global::<Settings>();
        crate::dock::look::set_plain(all.dock_opaque || all.dock_performance);
        snapshot(all)
    }

    fn reload_settings(&self) -> HostSettings {
        let fresh = Settings::load();
        let out = snapshot(&fresh);
        if let Ok(mut slot) = self.reloaded.lock() {
            *slot = Some(fresh);
        }
        out
    }

    fn after_reload(&self, _fresh: &HostSettings, cx: &mut App) {
        let loaded = self.reloaded.lock().ok().and_then(|mut s| s.take()).unwrap_or_else(Settings::load);
        loaded.apply_side_effects();
        crate::dock::look::set_plain(loaded.dock_opaque || loaded.dock_performance);
        cx.set_global(loaded);
        crate::ferry::apply(cx);
    }

    fn animations(&self) -> bool {
        crate::settings::animations()
    }

    fn build_sign(&self) -> Option<String> {
        Some(control::build_sign())
    }

    fn pipe_app(&self) -> &'static str {
        control::APP
    }

    fn tray_spec(&self) -> TraySpec {
        TraySpec {
            tooltip: "Rustyfiles Islet".into(),
            open: t!("Open Rustyfiles").into(),
            settings: t!("Islet settings").into(),
            quit: t!("Exit").into(),
        }
    }

    fn host_has_tray(&self) -> bool {
        rf_win::single_instance::is_announced(&crate::background::tray_sign())
    }

    fn on_tray_open(&self) {
        crate::dock::actions::run_rustyfiles(Vec::new());
    }

    fn open_settings(&self) {
        crate::dock::actions::run_rustyfiles(vec!["--settings=islet".to_string()]);
    }

    fn open_weather_settings(&self) {
        crate::dock::actions::run_rustyfiles(vec!["--settings=dock".to_string()]);
    }

    fn on_tray_quit(&self) {
        std::thread::spawn(|| {
            if !crate::search_pipe::ask_quit() {
                control::stop_now();
            }
        });
    }

    fn reveal_file(&self, path: PathBuf) {
        show_in_rustyfiles(path);
    }

    fn open_tools(&self, tool: Option<rf_tools::Tool>, files: Vec<PathBuf>, _cx: &mut App) {
        let n = tool.and_then(|t| rf_tools::Tool::ALL.iter().position(|x| *x == t)).map_or(String::new(), |i| i.to_string());
        let args = std::iter::once(format!("{}{n}", rf_islet::tools_window::ARG)).chain(files.iter().map(|f| f.to_string_lossy().into_owned())).collect();
        crate::dock::actions::run_rustyfiles(args);
    }

    fn snip_command(&self, out_file: &Path) -> Option<std::process::Command> {
        let exe = std::env::current_exe().ok()?;
        let mut cmd = std::process::Command::new(exe);
        cmd.arg(crate::snip::ARG).arg(format!("{}{}", crate::snip::OUT_ARG, out_file.display()));
        Some(cmd)
    }

    fn downloads_bridge(&self) -> Option<Box<dyn DownloadsBridge>> {
        crate::hyperdownload::running().map(|rpc| Box::new(HyperDownloadsRpc(rpc)) as Box<dyn DownloadsBridge>)
    }

    fn nearby_start(&self, watch: Box<dyn Fn(NearbyNews, &mut App) + 'static>, cx: &mut App) {
        use crate::ferry::News as F;
        crate::ferry::host_in_island(
            move |news, cx| {
                let mapped = match news {
                    F::Peers => NearbyNews::Peers,
                    F::Offer(o) => NearbyNews::Offer(o),
                    F::Receiving(o) => NearbyNews::Receiving(o),
                    F::Progress { transfer, done, total } => NearbyNews::Progress { transfer, done, total },
                    F::Finished { transfer, result } => NearbyNews::Finished { transfer, result },
                };
                watch(mapped, cx);
            },
            cx,
        );
    }

    fn nearby_peers(&self, cx: &App) -> Vec<rf_nearby::Peer> {
        crate::ferry::peers(cx)
    }

    fn nearby_send(&self, peer_id: &str, paths: &[PathBuf], cx: &mut App) -> Result<u64, String> {
        crate::ferry::send_paths(peer_id, paths, cx)
    }

    fn nearby_pair(&self, peer_id: &str, cx: &mut App) {
        crate::ferry::pair_with(peer_id, cx);
    }

    fn nearby_answer(&self, offer: &rf_nearby::Offer, accept: bool, cx: &mut App) {
        crate::ferry::answer_offer(offer, accept, cx);
    }

    fn nearby_cancel(&self, transfer: u64, cx: &App) {
        crate::ferry::cancel_transfer(transfer, cx);
    }

    fn nearby_why(&self, result: &rf_nearby::TransferResult) -> String {
        crate::ferry::why(result)
    }
}
