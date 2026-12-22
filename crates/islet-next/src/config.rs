//! Configuration, theme palettes, portable storage path, and Windows startup registration for Islet Next.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};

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
    Black,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Material {
    #[default]
    Mica,
    MicaAlt,
    Acrylic,
    Glass,
    Solid,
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
    pub material: Option<Material>,
    pub theme_file: String,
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
            material: None,
            theme_file: String::new(),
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
            islet: self.islet.for_host(match self.theme {
                ThemeMode::System => rf_islet::settings::SurfaceTheme::System,
                ThemeMode::Light => rf_islet::settings::SurfaceTheme::Light,
                ThemeMode::Dark => rf_islet::settings::SurfaceTheme::Dark,
                ThemeMode::Black => rf_islet::settings::SurfaceTheme::Black,
            }),
            weather_city: self.weather_city.clone(),
            weather_location: self.weather_location,
            plain_glass: self.plain_glass,
        }
    }

    pub fn window_material(&self) -> Material {
        self.material.unwrap_or(if self.plain_glass { Material::Solid } else { Material::Mica })
    }

    pub fn apply_runtime(&self) {
        set_theme_pref(self.theme);
        let colors = rf_islet::theme_file::parse_colors(&self.theme_file).unwrap_or_default();
        *COLORS.write().unwrap_or_else(|e| e.into_inner()) = colors;
        *MATERIAL.write().unwrap_or_else(|e| e.into_inner()) = self.window_material();
        rf_islet::glass::set_theme(self.to_host_settings().islet.surface_theme(), self.plain_glass);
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

type Colors = Vec<(String, Hsla)>;
static COLORS: std::sync::RwLock<(Colors, Colors)> = std::sync::RwLock::new((Vec::new(), Vec::new()));
static MATERIAL: std::sync::RwLock<Material> = std::sync::RwLock::new(Material::Mica);
static THEME_PREF: AtomicU8 = AtomicU8::new(0);

pub fn set_theme_pref(theme: ThemeMode) {
    let v = match theme {
        ThemeMode::System => 0,
        ThemeMode::Light => 1,
        ThemeMode::Dark => 2,
        ThemeMode::Black => 3,
    };
    THEME_PREF.store(v, Ordering::Relaxed);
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
        ThemeMode::Dark | ThemeMode::Black => true,
    };
    themed_palette(dark, theme == ThemeMode::Black)
}

fn themed_palette(dark: bool, black: bool) -> WindowPalette {
    let mut p = if dark { WindowPalette::dark() } else { WindowPalette::light() };
    if black {
        p.window_bg = hex(0);
        p.titlebar_bg = hexa(0, 0.);
        p.content_bg = hex(0);
        p.card_bg = hex(0x0A0A0A);
        p.text = hex(0xFFFFFF);
        p.text_secondary = hexa(0xFFFFFF, 0.72);
        p.text_tertiary = hexa(0xFFFFFF, 0.50);
        p.border = hexa(0xFFFFFF, 0.14);
        p.divider = hexa(0xFFFFFF, 0.12);
        p.hover = hexa(0xFFFFFF, 0.08);
        p.pressed = hexa(0xFFFFFF, 0.12);
        p.selection = hexa(0xFFFFFF, 0.11);
    } else if material() == Material::Solid {
        p.window_bg = if dark { hex(0x202020) } else { hex(0xF3F3F3) };
        p.content_bg = if dark { hex(0x191919) } else { hex(0xFAFAFA) };
    } else if !dark {
        p.content_bg = hexa(0xFFFFFF, 0.55);
    }
    let colors = COLORS.read().unwrap_or_else(|e| e.into_inner());
    for (key, color) in if dark { &colors.0 } else { &colors.1 } {
        match key.as_str() {
            "window_bg" => p.window_bg = *color,
            "titlebar_bg" => p.titlebar_bg = *color,
            "content_bg" => p.content_bg = *color,
            "card_bg" => p.card_bg = *color,
            "border" => p.border = *color,
            "divider" => p.divider = *color,
            "text" => p.text = *color,
            "text_secondary" => p.text_secondary = *color,
            "text_tertiary" => p.text_tertiary = *color,
            "accent" => p.accent = *color,
            "accent_text" => p.accent_text = *color,
            "hover" => p.hover = *color,
            "pressed" => p.pressed = *color,
            "selection" => p.selection = *color,
            "danger" => p.danger = *color,
            _ => {}
        }
    }
    p
}

pub fn current_palette(window: &Window) -> WindowPalette {
    let theme = match THEME_PREF.load(Ordering::Relaxed) {
        1 => ThemeMode::Light,
        2 => ThemeMode::Dark,
        3 => ThemeMode::Black,
        _ => ThemeMode::System,
    };
    palette_for(theme, window)
}

fn material() -> Material {
    *MATERIAL.read().unwrap_or_else(|e| e.into_inner())
}

pub fn cleartype_material(wanted: WindowBackgroundAppearance) -> WindowBackgroundAppearance {
    if THEME_PREF.load(Ordering::Relaxed) == 3 {
        return match wanted {
            WindowBackgroundAppearance::Transparent => WindowBackgroundAppearance::Transparent,
            _ => WindowBackgroundAppearance::Opaque,
        };
    }
    match wanted {
        WindowBackgroundAppearance::Transparent | WindowBackgroundAppearance::Opaque => wanted,
        _ if std::env::var_os("RUSTYFILES_NO_BACKDROP").is_none() && rf_win::osver::system_backdrops() => match material() {
            Material::Mica => WindowBackgroundAppearance::MicaBackdrop,
            Material::MicaAlt => WindowBackgroundAppearance::MicaAltBackdrop,
            Material::Acrylic => WindowBackgroundAppearance::Blurred,
            Material::Glass => WindowBackgroundAppearance::Transparent,
            Material::Solid => WindowBackgroundAppearance::Opaque,
        },
        _ => WindowBackgroundAppearance::Opaque,
    }
}

#[derive(Default)]
struct WindowMaterial {
    applied: Option<(WindowBackgroundAppearance, bool)>,
    glass: Option<isize>,
}

impl Drop for WindowMaterial {
    fn drop(&mut self) {
        if let Some(hwnd) = self.glass.take() {
            rf_win::glass::detach(hwnd);
        }
    }
}

#[derive(Default)]
struct WindowMaterials(std::collections::HashMap<gpui_kit::WindowId, WindowMaterial>);
impl gpui_kit::Global for WindowMaterials {}

pub fn apply_window_material(window: &mut Window, cx: &mut gpui_kit::App) {
    let wanted = cleartype_material(WindowBackgroundAppearance::MicaBackdrop);
    let dark = match THEME_PREF.load(Ordering::Relaxed) {
        1 => false,
        2 | 3 => true,
        _ => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
    };
    let hwnd = rf_islet::ui::hwnd_of(window);
    if hwnd == 0 { return; }
    if !cx.has_global::<WindowMaterials>() {
        cx.set_global(WindowMaterials::default());
        cx.on_window_closed(|cx, id| {
            cx.global_mut::<WindowMaterials>().0.remove(&id);
        }).detach();
    }
    let id = window.window_handle().window_id();
    if let Some(state) = cx.global::<WindowMaterials>().0.get(&id)
        && state.applied == Some((wanted, dark))
    {
        if state.glass.is_some() && matches!(rf_win::glass::state(hwnd), rf_win::glass::GlassState::Failed(_)) {
            rf_win::glass::detach(hwnd);
            cx.global_mut::<WindowMaterials>().0.get_mut(&id).unwrap().glass = None;
            window.set_background_appearance(WindowBackgroundAppearance::Opaque);
        }
        return;
    }
    let state = cx.global_mut::<WindowMaterials>().0.entry(id).or_default();
    state.applied = Some((wanted, dark));
    rf_win::window::set_dark_mode(hwnd, dark);
    if wanted == WindowBackgroundAppearance::Transparent {
        window.set_background_appearance(wanted);
        if rf_win::glass::attach(hwnd, dark) {
            state.glass = Some(hwnd);
        } else {
            window.set_background_appearance(WindowBackgroundAppearance::Opaque);
        }
    } else {
        if let Some(old) = state.glass.take() { rf_win::glass::detach(old); }
        window.set_background_appearance(wanted);
    }
}

/// Initializes and syncs `gpui_component::Theme` (transparent root background for Mica, selection color, and Windows 11 font).
pub fn apply_component_theme(cx: &mut gpui_kit::App) {
    use gpui_kit::component::theme::{Theme, ThemeMode as GpuiThemeMode};
    let pref = cx.try_global::<StandaloneSettings>().map(|s| s.theme).unwrap_or(ThemeMode::System);
    match pref {
        ThemeMode::Light => Theme::change(GpuiThemeMode::Light, None, cx),
        ThemeMode::Dark | ThemeMode::Black => Theme::change(GpuiThemeMode::Dark, None, cx),
        ThemeMode::System => Theme::sync_system_appearance(None, cx),
    }
    // Keep the component root clear so the Mica backdrop shows through cleanly instead of a white layer.
    Theme::update(cx, |t| t.background = gpui_kit::transparent_black());
    Theme::update(cx, |t| {
        let dark = t.mode.is_dark();
        let p = themed_palette(dark, pref == ThemeMode::Black);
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
        s.theme = ThemeMode::Black;
        s.material = Some(Material::Glass);
        s.theme_file = "[dark]\naccent = '#123456'".into();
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
    fn old_settings_keep_the_plain_window_preference() {
        let s: StandaloneSettings = toml::from_str("plain_glass = true").unwrap();
        assert_eq!(s.window_material(), Material::Solid);
        let s: StandaloneSettings = toml::from_str("").unwrap();
        assert_eq!(s.window_material(), Material::Mica);
    }

    #[test]
    fn format_run_value_quotes_path() {
        let exe = PathBuf::from(r"C:\Program Files\Islet Next\islet.exe");
        assert_eq!(format_run_value(&exe), r#""C:\Program Files\Islet Next\islet.exe""#);
    }
}
