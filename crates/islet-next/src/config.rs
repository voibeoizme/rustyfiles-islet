//! Configuration, theme palettes, portable storage path, and Windows startup registration for Islet Next.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use gpui_kit::{Hsla, Window, WindowAppearance, WindowBackgroundAppearance, rgb};
use rf_islet::host::HostSettings;
use rf_islet::i18n::Lang;
use rf_islet::settings::IsletSettings;
use rf_islet::ui::theme::WindowPalette;
use serde::{Deserialize, Serialize};

pub const ENV_CONFIG_DIR: &str = "ISLET_NEXT_CONFIG_DIR";
pub const STARTUP_VALUE_NAME: &str = "IsletNext";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LangMode {
    #[default]
    System,
    Vi,
    En,
}

impl LangMode {
    pub fn to_islet(self) -> Lang {
        match self {
            LangMode::System => Lang::System,
            LangMode::Vi => Lang::Vi,
            LangMode::En => Lang::En,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_islet() -> IsletSettings {
    IsletSettings { enabled: true, ..Default::default() }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StandaloneSettings {
    #[serde(default = "default_islet")]
    pub islet: IsletSettings,
    pub weather_city: String,
    #[serde(default = "default_true")]
    pub weather_location: bool,
    pub plain_glass: bool,
    pub theme: ThemeMode,
    pub lang: LangMode,
    pub start_with_windows: bool,
    #[serde(default = "default_true")]
    pub nearby_enabled: bool,
    pub nearby_name: String,
    #[serde(default = "default_true")]
    pub nearby_auto_accept_trusted: bool,
}

impl Default for StandaloneSettings {
    fn default() -> Self {
        Self {
            islet: default_islet(),
            weather_city: String::new(),
            weather_location: true,
            plain_glass: false,
            theme: ThemeMode::System,
            lang: LangMode::System,
            start_with_windows: false,
            nearby_enabled: true,
            nearby_name: String::new(),
            nearby_auto_accept_trusted: true,
        }
    }
}

impl gpui_kit::Global for StandaloneSettings {}

#[cfg(test)]
pub fn format_run_value(exe: &std::path::Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Resolves the Islet Next config/data folder:
/// 1. `ISLET_NEXT_CONFIG_DIR` if set and non-empty
/// 2. Portable `<root>/data` if `.portable` exists next to `islet.exe` or in its parent (`current/` layout)
/// 3. `%APPDATA%\islet-next`
pub fn app_dir() -> Option<PathBuf> {
    if let Some(env) = std::env::var_os(ENV_CONFIG_DIR)
        && !env.is_empty()
    {
        return Some(PathBuf::from(env));
    }
    if let Some(p) = rf_win::portable::data_dir() {
        return Some(p);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
        && dir.join(".portable").is_file()
    {
        return Some(dir.join("data"));
    }
    dirs::config_dir().map(|d| d.join("islet-next"))
}

pub fn settings_file() -> Option<PathBuf> {
    app_dir().map(|d| d.join("settings.toml"))
}

impl StandaloneSettings {
    pub fn load() -> Self {
        let Some(path) = settings_file() else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut parsed: Self = toml::from_str(&raw).unwrap_or_default();
        // Standalone app keeps its island enabled when running.
        parsed.islet.enabled = true;
        parsed
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = settings_file() else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no app_dir"));
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = toml::to_string_pretty(self).map_err(|e| std::io::Error::other(e.to_string()))?;
        std::fs::write(path, body)
    }

    pub fn to_host_settings(&self) -> HostSettings {
        HostSettings {
            islet: self.islet.clone(),
            weather_city: self.weather_city.clone(),
            weather_location: self.weather_location,
            plain_glass: self.plain_glass,
        }
    }

    pub fn apply_runtime(&self) {
        set_theme_pref(self.theme);
        set_plain_pref(self.plain_glass);
        rf_islet::glass::set_plain(self.plain_glass);
        rf_islet::i18n::set_lang(self.lang.to_islet());
    }
}

pub fn apply_startup_registry(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    rf_win::dialogs::set_start_with_windows_as(STARTUP_VALUE_NAME, &exe, &[], enabled).map_err(|e| e.to_string())
}

pub fn startup_registry_enabled() -> bool {
    rf_win::dialogs::starts_with_windows_as(STARTUP_VALUE_NAME)
}

static THEME_PREF: AtomicU8 = AtomicU8::new(0);
static PLAIN_GLASS: AtomicBool = AtomicBool::new(false);

pub fn set_theme_pref(theme: ThemeMode) {
    let v = match theme {
        ThemeMode::System => 0,
        ThemeMode::Light => 1,
        ThemeMode::Dark => 2,
    };
    THEME_PREF.store(v, Ordering::Relaxed);
}

pub fn set_plain_pref(plain: bool) {
    PLAIN_GLASS.store(plain, Ordering::Relaxed);
}

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

fn hexa(c: u32, a: f32) -> Hsla {
    let mut h: Hsla = rgb(c).into();
    h.a = a;
    h
}

pub fn palette_for(theme: ThemeMode, window: &Window) -> WindowPalette {
    let dark = match theme {
        ThemeMode::System => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
    };
    let mut p = if dark { WindowPalette::dark() } else { WindowPalette::light() };
    if PLAIN_GLASS.load(Ordering::Relaxed) {
        p.window_bg = if dark { hex(0x202020) } else { hex(0xF3F3F3) };
        p.content_bg = if dark { hex(0x191919) } else { hex(0xFAFAFA) };
    } else if !dark {
        p.content_bg = hexa(0xFFFFFF, 0.55);
    }
    p
}

pub fn current_palette(window: &Window) -> WindowPalette {
    let theme = match THEME_PREF.load(Ordering::Relaxed) {
        1 => ThemeMode::Light,
        2 => ThemeMode::Dark,
        _ => ThemeMode::System,
    };
    palette_for(theme, window)
}

pub fn cleartype_material(wanted: WindowBackgroundAppearance) -> WindowBackgroundAppearance {
    if PLAIN_GLASS.load(Ordering::Relaxed) {
        return match wanted {
            WindowBackgroundAppearance::Transparent => WindowBackgroundAppearance::Transparent,
            _ => WindowBackgroundAppearance::Opaque,
        };
    }
    match wanted {
        WindowBackgroundAppearance::Transparent | WindowBackgroundAppearance::Opaque => wanted,
        _ if std::env::var_os("RUSTYFILES_NO_BACKDROP").is_none() && rf_win::osver::system_backdrops() => wanted,
        _ => WindowBackgroundAppearance::Opaque,
    }
}

/// Initializes and syncs `gpui_component::Theme` (transparent root background for Mica, selection color, and Windows 11 font).
pub fn apply_component_theme(cx: &mut gpui_kit::App) {
    use gpui_kit::component::theme::{Theme, ThemeMode as GpuiThemeMode};
    let pref = cx.try_global::<StandaloneSettings>().map(|s| s.theme).unwrap_or(ThemeMode::System);
    match pref {
        ThemeMode::Light => Theme::change(GpuiThemeMode::Light, None, cx),
        ThemeMode::Dark => Theme::change(GpuiThemeMode::Dark, None, cx),
        ThemeMode::System => Theme::sync_system_appearance(None, cx),
    }
    // Keep the component root clear so the Mica backdrop shows through cleanly instead of a white layer.
    Theme::update(cx, |t| t.background = gpui_kit::transparent_black());
    Theme::update(cx, |t| {
        let dark = t.mode.is_dark();
        let p = if dark { WindowPalette::dark() } else { WindowPalette::light() };
        t.selection = p.accent.opacity(if dark { 0.45 } else { 0.32 });
    });
    if std::path::Path::new(r"C:\Windows\Fonts\SegUIVar.ttf").exists() {
        Theme::update(cx, |t| t.font_family = "Segoe UI Variable Text".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_have_island_enabled() {
        let s = StandaloneSettings::default();
        assert!(s.islet.enabled);
        assert!(s.weather_location);
        assert!(s.nearby_enabled);
        assert_eq!(s.theme, ThemeMode::System);
        assert_eq!(s.lang, LangMode::System);
    }

    #[test]
    fn settings_toml_roundtrip() {
        let mut s = StandaloneSettings::default();
        s.weather_city = "Hanoi".into();
        s.weather_location = false;
        s.theme = ThemeMode::Dark;
        s.lang = LangMode::Vi;
        s.plain_glass = true;
        s.start_with_windows = true;
        s.islet.scale = 100;
        s.islet.light = true;

        let encoded = toml::to_string_pretty(&s).unwrap();
        let decoded: StandaloneSettings = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded, s);
    }

    #[test]
    fn format_run_value_quotes_path() {
        let exe = PathBuf::from(r"C:\Program Files\Islet Next\islet.exe");
        assert_eq!(format_run_value(&exe), r#""C:\Program Files\Islet Next\islet.exe""#);
    }
}
