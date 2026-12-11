#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod host;
mod nearby;
mod settings_win;
mod snip;

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use futures::StreamExt as _;
use rf_islet::pipe::STANDALONE_APP;
use rf_win::single_instance::Role;

use host::{StandaloneHost, UiAction};

struct FileLogger {
    file: Option<Mutex<std::fs::File>>,
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        if let Some(m) = &self.file
            && let Ok(mut f) = m.lock()
        {
            let _ = writeln!(f, "[{}] {}: {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {
        if let Some(m) = &self.file
            && let Ok(mut f) = m.lock()
        {
            let _ = f.flush();
        }
    }
}

fn init_logging() {
    let file = config::app_dir().and_then(|dir| {
        let _ = std::fs::create_dir_all(&dir);
        std::fs::OpenOptions::new().create(true).append(true).open(dir.join("islet-next.log")).ok().map(Mutex::new)
    });
    let logger = Box::new(FileLogger { file });
    if log::set_boxed_logger(logger).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    std::panic::set_hook(Box::new(|info| {
        if let Some(dir) = config::app_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("crash.log"), format!("{info}\n"));
        }
        log::error!("panic: {info}");
    }));
}

fn parse_launch_args() -> (bool, bool, Vec<PathBuf>) {
    let mut args = std::env::args().skip(1);
    let mut open_settings = false;
    let mut snip_mode = false;
    let mut files = Vec::new();
    let mut first = true;
    while let Some(arg) = args.next() {
        if first {
            first = false;
            if snip::is_arg(Some(&arg)) {
                snip_mode = true;
                break;
            }
        }
        if arg == "--settings" {
            open_settings = true;
        } else if let Some(rest) = arg.strip_prefix("--tools=") {
            if !rest.is_empty() {
                files.push(PathBuf::from(rest));
            }
        } else if arg == "--tools" {
            // Remaining args handled in the loop as paths.
        } else if !arg.starts_with("--") {
            files.push(PathBuf::from(arg));
        }
    }
    (snip_mode, open_settings, files)
}

fn main() {
    velopack::VelopackApp::build().set_auto_apply_on_startup(false).run();
    init_logging();

    let (snip_mode, open_settings, files) = parse_launch_args();
    rf_islet::ui::theme::set_palette_provider(config::current_palette);
    rf_islet::ui::theme::set_material_provider(config::cleartype_material);
    rf_islet::ui::theme::set_window_style(config::apply_window_material);
    if snip_mode {
        gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(|cx| {
            rf_win::shell::mark_ui_thread();
            gpui_kit::init(cx);
            rf_islet::storage::set_app_dir(config::app_dir);
            rf_islet::pipe::set_pipe_app(STANDALONE_APP);
            let s = config::StandaloneSettings::load();
            s.apply_runtime();
            cx.set_global(s);
            config::apply_component_theme(cx);
            cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
            snip::run_standalone(cx);
        });
        return;
    }

    let forward_msg = if !files.is_empty() {
        rf_islet::pipe::tools_line(&files)
    } else if open_settings {
        "settings".to_string()
    } else {
        // Re-launching islet.exe while already running opens its settings so the user gets immediate feedback.
        "settings".to_string()
    };

    let _instance = match rf_win::single_instance::acquire_app(STANDALONE_APP, &forward_msg) {
        Role::Forwarded => return,
        Role::Primary(guard) => guard,
    };

    let (pipe_tx, pipe_rx) = futures::channel::mpsc::unbounded::<String>();
    let (ui_tx, mut ui_rx) = futures::channel::mpsc::unbounded::<UiAction>();

    {
        let pipe_tx = pipe_tx.clone();
        let ui_tx = ui_tx.clone();
        rf_win::single_instance::serve_app(STANDALONE_APP, move |line| {
            let trimmed = line.trim();
            if trimmed == "settings" {
                let _ = ui_tx.unbounded_send(UiAction::OpenSettings);
            } else if trimmed == "weather-settings" {
                let _ = ui_tx.unbounded_send(UiAction::OpenWeatherSettings);
            } else {
                let _ = pipe_tx.unbounded_send(line);
            }
        });
    }

    if open_settings {
        let _ = ui_tx.unbounded_send(UiAction::OpenSettings);
    }
    if !files.is_empty() {
        let _ = ui_tx.unbounded_send(UiAction::OpenTools(files));
    }

    let host = Arc::new(StandaloneHost::new(ui_tx));
    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
        rf_win::shell::mark_ui_thread();
        gpui_kit::init(cx);
        rf_islet::storage::set_app_dir(config::app_dir);
        rf_islet::pipe::set_pipe_app(STANDALONE_APP);
        rf_islet::ui::set_reveal_file(host::reveal_in_explorer);

        let initial = config::StandaloneSettings::load();
        initial.apply_runtime();
        cx.set_global(initial);
        config::apply_component_theme(cx);

        cx.spawn(async move |cx| {
            while let Some(action) = ui_rx.next().await {
                cx.update(|cx| match action {
                    UiAction::OpenTools(files) => {
                        rf_islet::tools_window::open_standalone(None, files, cx);
                    }
                    UiAction::OpenSettings => settings_win::open(cx),
                    UiAction::OpenWeatherSettings => settings_win::open_weather(cx),
                });
            }
        })
        .detach();

        rf_islet::island::run(host.clone(), Some(pipe_rx), cx);
        cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
    });
}
