//! Storage location for Islet data (`islet-notes.json`, `islet-clips.json`, `islet-folders.json`, `islet-state.json`).
//!
//! Defaults to `%APPDATA%\islet-next` (or `<exe>\data` when `.portable` is next to the executable). `rf-app` hooks this to its own
//! `settings::app_dir` so Rustyfiles + Islet keeps storing its files under Rustyfiles' data folder.

use std::path::PathBuf;
use std::sync::RwLock;

type DirFn = fn() -> Option<PathBuf>;

static APP_DIR: RwLock<Option<DirFn>> = RwLock::new(None);

/// Registers the host's data directory resolver. Called once at startup by `rf-app` (or `islet-next`).
pub fn set_app_dir(f: DirFn) {
    if let Ok(mut slot) = APP_DIR.write() {
        *slot = Some(f);
    }
}

/// The directory where Islet stores its persistent JSON state files.
pub fn app_dir() -> Option<PathBuf> {
    if let Ok(slot) = APP_DIR.read()
        && let Some(f) = *slot
    {
        return f();
    }
    rf_win::portable::data_dir().or_else(|| dirs::config_dir().map(|d| d.join("islet-next")))
}
