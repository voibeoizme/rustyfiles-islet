//! Islet's settings: the ones the Islet app (1.0.8) had, minus what rustyfiles already has its own of (theme, language, start with
//! Windows) and what was dropped (the AI usage hub, Claude / Codex / Gemini sessions, accounts, cloud). Kept in `settings.toml` as the
//! `[islet]` table. Every field has a default, so a file from before Islet, or one missing a field, reads as the defaults.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum IdleLayout {
    #[default]
    Single,
    Two,
    Three,
}

impl IdleLayout {
    pub fn choices() -> Vec<(Self, String)> {
        vec![(Self::Single, crate::t!("1 island").into()), (Self::Two, crate::t!("2 islands").into()), (Self::Three, crate::t!("3 islands").into())]
    }
}

/// Which monitor the island stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum IsletScreen {
    /// The primary monitor (Islet's default).
    #[default]
    Primary,
    /// The monitor the mouse pointer is on when the island appears.
    Pointer,
}

/// What a screen recording takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RecordArea {
    /// A region the user drags (Islet's default).
    #[default]
    Region,
    /// The whole screen.
    Screen,
}

/// Where the music card's effect takes its colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MusicColors {
    /// The island's skin (Islet's default).
    #[default]
    Skin,
    /// The cover art of each track.
    Cover,
}

/// The music card's effects, by the id Islet stored, in Islet's order.
pub const MUSIC_EFFECTS: [&str; 12] = ["none", "eq", "breathe", "retro", "drop", "neon", "aurora", "bolt", "wave", "marquee", "spark", "pulse"];

pub const DEFAULT_SCALE: u8 = 85;
pub const SCALES: [u8; 8] = [80, 85, 90, 95, 100, 105, 110, 115];

/// Old settings offered 70 and 130. Keep them at the nearest end of the new slider.
pub fn scale_index(value: u8) -> usize {
    let value = if (50..=200).contains(&value) { value } else { DEFAULT_SCALE };
    SCALES.iter().position(|&step| value <= step + 2).unwrap_or(SCALES.len() - 1)
}

/// The animation speeds offered, in tenths (Islet's three buttons: 1.0, 1.4 (default), 1.8).
pub const SPEEDS: [u8; 3] = [10, 14, 18];

/// The frame rates offered for a recording.
pub const FPS: [u8; 3] = [24, 30, 60];

/// How many app shortcuts the Home tab holds.
pub const HOME_APPS: usize = 6;

/// The items the idle island can show, by the id stored in `rest_items`, in the order they are first offered.
pub const REST_IDS: [&str; 7] = ["weather", "time", "date", "lunar", "battery", "countdown", "text"];

/// One item of the idle island's list: its id (one of [`REST_IDS`]) and whether it shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RestEntry {
    pub id: String,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IsletSettings {
    // ---- general
    /// The one switch: the island runs only while this is on (off until asked for).
    pub enabled: bool,
    /// Island size in percent ([`SCALES`]).
    pub scale: u8,
    pub screen: IsletScreen,
    /// Animation speed in tenths ([`SPEEDS`]).
    pub speed: u8,
    /// A light island instead of the dark one.
    pub light: bool,
    pub theme: Option<SurfaceTheme>,
    /// Step aside for other windows (Islet's "Nhường chỗ cho cửa sổ khác"): the island hides under a full-screen app.
    pub yield_to_windows: bool,
    /// Show the island in screenshots and recordings, screen sharing included.
    pub in_capture: bool,
    /// Short notices on the island (a clipboard update; never its content).
    pub notifications: bool,
    // ---- music
    pub music: bool,
    pub lyrics: bool,
    /// The card's effect, one of [`MUSIC_EFFECTS`].
    pub music_effect: String,
    pub music_colors: MusicColors,
    // ---- clock and weather
    /// The weather on the idle island.
    pub rest_weather: bool,
    /// The date on the idle island, before the time (as Islet).
    pub rest_date: bool,
    /// The time as 24 hours ("07:40") and the date as day/month/year, as Islet; off: as Windows writes them.
    pub clock_24h: bool,
    /// The weather card on the big island's Home tab (Islet's "Trang chủ").
    pub home_weather: bool,
    /// The app shortcuts under the Home tab's music card (programs, shortcuts or links on disk), at most [`HOME_APPS`].
    pub home_apps: Vec<String>,
    // ---- battery and Bluetooth
    /// Batteries of Bluetooth devices (headphones, mouse...).
    pub device_batteries: bool,
    /// A card at 15 % (this PC and Bluetooth devices).
    pub low_battery: bool,
    // ---- clipboard
    pub clipboard: bool,
    pub quick_paste: bool,
    // ---- file sharing
    pub lan_receive: bool,
    /// The name other devices see this PC by (empty: the computer's name).
    pub device_name: String,
    /// HyperDownload's downloads on the island: their progress, and a notice when one ends.
    pub downloads: bool,
    // ---- capture
    pub screenshot: bool,
    pub screenshot_edit_first: bool,
    pub screenshot_autosave: bool,
    pub recording: bool,
    pub screenshot_hotkey: String,
    pub recording_hotkey: String,
    pub record_area: RecordArea,
    pub record_fps: u8,
    pub record_cursor: bool,
    pub record_cursor_highlight: bool,
    pub record_microphone: bool,
    pub record_system_audio: bool,
    // ---- quick alerts (volume, brightness, battery) and the idle island
    /// Islet takes the volume keys and shows the volume on the island (the Windows volume box stays away).
    pub flash_volume: bool,
    pub flash_brightness: bool,
    pub flash_battery: bool,
    /// The wheel over the resting island changes the volume (with Ctrl: the brightness).
    pub scroll_adjust: bool,
    /// The idle island's items in order, `None` until the user changes them: then they follow `rest_weather` and `rest_date`.
    /// Read it through [`IsletSettings::rest_list`].
    pub rest_items: Option<Vec<RestEntry>>,
    pub idle_layout: IdleLayout,
    /// The idle island's own line (a signature), as typed.
    pub rest_text: String,
    /// The one countdown: its name and its day (`YYYY-MM-DD`).
    pub countdown_name: String,
    pub countdown_date: String,
}

/// Empty disables the shortcut. Windows' parser accepts the same syntax as the Rustyfiles shortcut editor.
pub fn capture_hotkey(input: &str, other: &str) -> Option<String> {
    let key = input.trim().to_ascii_lowercase();
    let key = if key.contains('+') {
        key.split('+').map(str::trim).collect::<Vec<_>>().join("-")
    } else {
        key
    };
    if key.is_empty() { return Some(key); }
    let chord = rf_win::hotkey::parse(&key)?;
    (Some(chord) != rf_win::hotkey::parse(other)).then_some(key)
}

#[cfg(test)]
#[test]
fn capture_shortcuts_can_be_cleared_and_cannot_share_a_chord() {
    assert_eq!(capture_hotkey("Ctrl + Alt + S", "").as_deref(), Some("ctrl-alt-s"));
    assert_eq!(capture_hotkey("alt-ctrl-s", "ctrl-alt-s"), None);
    assert_eq!(capture_hotkey("s", ""), None);
    assert_eq!(capture_hotkey("  ", "ctrl-alt-s").as_deref(), Some(""));
}

impl Default for IsletSettings {
    fn default() -> Self {
        // (Islet 1.0.8's own defaults, AppSettings() and FeatureSettings)
        Self {
            enabled: false,
            scale: DEFAULT_SCALE,
            screen: IsletScreen::Primary,
            speed: 14,
            light: false,
            theme: None,
            yield_to_windows: false,
            in_capture: false,
            notifications: true,
            music: true,
            lyrics: true,
            music_effect: "neon".into(),
            music_colors: MusicColors::Skin,
            rest_weather: true,
            rest_date: true,
            clock_24h: true,
            home_weather: true,
            home_apps: Vec::new(),
            device_batteries: true,
            low_battery: true,
            clipboard: true,
            quick_paste: true,
            lan_receive: true,
            device_name: String::new(),
            downloads: true,
            screenshot: true,
            screenshot_edit_first: false,
            screenshot_autosave: true,
            recording: true,
            screenshot_hotkey: String::new(),
            recording_hotkey: String::new(),
            record_area: RecordArea::Region,
            record_fps: 30,
            record_cursor: true,
            record_cursor_highlight: false,
            record_microphone: false,
            record_system_audio: true,
            flash_volume: true,
            flash_brightness: true,
            flash_battery: true,
            scroll_adjust: true,
            rest_items: None,
            idle_layout: IdleLayout::Single,
            rest_text: String::new(),
            countdown_name: String::new(),
            countdown_date: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceTheme { Auto, System, Light, Dark, Black, App }

impl SurfaceTheme {
    pub const ALL: [Self; 6] = [Self::Auto, Self::System, Self::Light, Self::Dark, Self::Black, Self::App];

    pub fn resolve(self, app: Self) -> Self {
        if self == Self::App { app } else { self }
    }

    pub fn dark(self, system_dark: bool) -> bool {
        match self {
            Self::Dark | Self::Black => true,
            Self::Light => false,
            _ => system_dark,
        }
    }

    pub fn choices(vi: bool, standalone: bool) -> Vec<(Self, String)> {
        let labels = if vi {
            ["Tự động", "Hệ thống", "Sáng", "Tối", "Đen OLED", if standalone { "Theo ứng dụng" } else { "Theo RustyFiles" }]
        } else {
            ["Auto", "System", "Light", "Dark", "OLED black", if standalone { "Follow app" } else { "Follow RustyFiles" }]
        };
        Self::ALL.into_iter().zip(labels.map(String::from)).collect()
    }
}

impl IsletSettings {
    pub fn surface_theme(&self) -> SurfaceTheme {
        self.theme.unwrap_or(if self.light { SurfaceTheme::Light } else { SurfaceTheme::Dark })
    }

    // Resolve only the runtime copy. Keep the user's choice in the saved settings.
    pub fn for_host(&self, app: SurfaceTheme) -> Self {
        let theme = self.surface_theme().resolve(app);
        Self { theme: Some(theme), light: !theme.dark(true), ..self.clone() }
    }

    /// The idle island's items, in order, always all of [`REST_IDS`]: what the user set (unknown ids and repeats dropped, missing ones
    /// added at the end, off), or with nothing set the weather, the time and the date as the old switches say.
    pub fn rest_list(&self) -> Vec<RestEntry> {
        let mut out: Vec<RestEntry> = Vec::new();
        match &self.rest_items {
            Some(list) => {
                for e in list {
                    if REST_IDS.contains(&e.id.as_str()) && !out.iter().any(|o| o.id == e.id) {
                        out.push(e.clone());
                    }
                }
                for id in REST_IDS {
                    if !out.iter().any(|o| o.id == id) {
                        out.push(RestEntry { id: id.into(), on: false });
                    }
                }
            }
            None => {
                for id in REST_IDS {
                    let on = match id {
                        "weather" => self.rest_weather,
                        "time" => true,
                        "date" => self.rest_date,
                        _ => false,
                    };
                    out.push(RestEntry { id: id.into(), on });
                }
            }
        }
        out
    }

    /// The effect as one of [`MUSIC_EFFECTS`] (an unknown id reads as Islet's default, "neon").
    pub fn effect(&self) -> &'static str {
        MUSIC_EFFECTS.iter().copied().find(|e| *e == self.music_effect).unwrap_or("neon")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_islets_and_the_island_is_off() {
        let d = IsletSettings::default();
        assert!(!d.enabled);
        assert!(SCALES.contains(&d.scale) && SPEEDS.contains(&d.speed) && FPS.contains(&d.record_fps));
        assert_eq!(d.effect(), "neon");
    }

    #[test]
    fn an_old_file_and_a_partial_table_read_as_defaults() {
        let s: IsletSettings = toml::from_str("").unwrap();
        assert_eq!(s, IsletSettings::default());
        let s: IsletSettings = toml::from_str("enabled = true\nscreen = \"pointer\"\n").unwrap();
        assert!(s.enabled && s.screen == IsletScreen::Pointer && s.music);
    }

    fn listed(l: &[RestEntry]) -> Vec<(String, bool)> {
        l.iter().map(|e| (e.id.clone(), e.on)).collect()
    }

    fn pairs(v: &[(&str, bool)]) -> Vec<(String, bool)> {
        v.iter().map(|(i, o)| (i.to_string(), *o)).collect()
    }

    #[test]
    fn fixed_modes_ignore_the_system_and_sync_tracks_the_host() {
        for dark in [false, true] {
            assert_eq!(SurfaceTheme::System.dark(dark), dark);
            assert!(!SurfaceTheme::Light.dark(dark));
            assert!(SurfaceTheme::Dark.dark(dark));
            assert!(SurfaceTheme::Black.dark(dark));
        }
        let s = IsletSettings { theme: Some(SurfaceTheme::App), ..Default::default() };
        assert!(s.for_host(SurfaceTheme::Light).light);
        assert!(!s.for_host(SurfaceTheme::Dark).light);
        assert_eq!(s.surface_theme(), SurfaceTheme::App);
    }

    #[test]
    fn surface_theme_preserves_legacy_and_resolves_only_the_runtime_copy() {
        let mut s: IsletSettings = toml::from_str("light = true").unwrap();
        assert_eq!(s.surface_theme(), SurfaceTheme::Light);
        assert_eq!(IsletSettings::default().surface_theme(), SurfaceTheme::Dark);
        for mode in SurfaceTheme::ALL {
            s.theme = Some(mode);
            let saved = toml::to_string(&s).unwrap();
            let loaded: IsletSettings = toml::from_str(&saved).unwrap();
            let runtime = loaded.for_host(SurfaceTheme::Black);
            assert_eq!(runtime.surface_theme(), if mode == SurfaceTheme::App { SurfaceTheme::Black } else { mode });
            assert_eq!(loaded.theme, Some(mode));
        }
    }

    #[test]
    fn capture_settings_preserve_instant_copy_and_can_be_changed_independently() {
        let mut s: IsletSettings = toml::from_str("").unwrap();
        assert!(!s.screenshot_edit_first && s.screenshot_autosave);
        for edit in [true, false] {
            for save in [true, false] {
                s.screenshot_edit_first = edit;
                s.screenshot_autosave = save;
                let back: IsletSettings = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
                assert_eq!((back.screenshot_edit_first, back.screenshot_autosave), (edit, save));
            }
        }
    }

    #[test]
    fn split_layout_is_optional_and_persistent() {
        let mut s: IsletSettings = toml::from_str("").unwrap();
        assert_eq!(s.idle_layout, IdleLayout::Single);
        for layout in [IdleLayout::Two, IdleLayout::Three] {
            s.idle_layout = layout;
            let saved = toml::to_string(&s).unwrap();
            assert_eq!(toml::from_str::<IsletSettings>(&saved).unwrap().idle_layout, layout);
        }
    }

    #[test]
    fn the_default_list_is_weather_time_date_then_off_items() {
        let want = pairs(&[("weather", true), ("time", true), ("date", true), ("lunar", false), ("battery", false), ("countdown", false), ("text", false)]);
        assert_eq!(listed(&IsletSettings::default().rest_list()), want);
    }

    #[test]
    fn a_file_without_the_new_keys_reads_as_before() {
        let s: IsletSettings = toml::from_str("rest_weather = false\n").unwrap();
        let want = pairs(&[("weather", false), ("time", true), ("date", true), ("lunar", false), ("battery", false), ("countdown", false), ("text", false)]);
        assert_eq!(listed(&s.rest_list()), want);
        let s: IsletSettings = toml::from_str("rest_date = false\n").unwrap();
        assert!(!listed(&s.rest_list()).contains(&("date".to_string(), true)));
    }

    #[test]
    fn an_explicit_list_wins_over_the_old_switches() {
        let s: IsletSettings = toml::from_str("rest_weather = true\nrest_items = [{ id = \"date\", on = true }, { id = \"time\", on = true }]\n").unwrap();
        let want = pairs(&[("date", true), ("time", true), ("weather", false), ("lunar", false), ("battery", false), ("countdown", false), ("text", false)]);
        assert_eq!(listed(&s.rest_list()), want);
    }

    #[test]
    fn unknown_and_duplicate_ids_are_dropped() {
        let s: IsletSettings = toml::from_str("rest_items = [{ id = \"zzz\", on = true }, { id = \"time\", on = true }, { id = \"time\", on = false }]\n").unwrap();
        let l = listed(&s.rest_list());
        assert_eq!(l.iter().filter(|(i, _)| i == "time").count(), 1);
        assert!(l.contains(&("time".to_string(), true)), "the first one wins");
        assert!(l.iter().all(|(i, _)| i != "zzz"));
        assert_eq!(l.len(), 7);
    }

    #[test]
    fn the_list_round_trips_through_toml() {
        let mut s = IsletSettings::default();
        s.rest_items = Some(vec![RestEntry { id: "text".into(), on: true }, RestEntry { id: "time".into(), on: true }]);
        s.rest_text = "Khôi".into();
        s.countdown_date = "2027-02-06".into();
        let back: IsletSettings = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(listed(&back.rest_list())[0], ("text".to_string(), true));
    }

    #[test]
    fn new_flash_switches_default_on_and_the_text_empty() {
        let d = IsletSettings::default();
        assert!(d.flash_volume && d.flash_brightness && d.flash_battery && d.scroll_adjust);
        assert!(d.rest_items.is_none() && d.rest_text.is_empty() && d.countdown_name.is_empty() && d.countdown_date.is_empty());
        let s: IsletSettings = toml::from_str("").unwrap();
        assert!(s.flash_volume && s.scroll_adjust);
    }

    #[test]
    fn an_unknown_effect_reads_as_neon() {
        let s = IsletSettings { music_effect: "disco".into(), ..Default::default() };
        assert_eq!(s.effect(), "neon");
    }
}
