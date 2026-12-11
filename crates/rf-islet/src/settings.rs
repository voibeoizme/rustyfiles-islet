//! Islet's settings: the ones the Islet app (1.0.8) had, minus what rustyfiles already has its own of (theme, language, start with
//! Windows) and what was dropped (the AI usage hub, Claude / Codex / Gemini sessions, accounts, cloud). Kept in `settings.toml` as the
//! `[islet]` table. Every field has a default, so a file from before Islet, or one missing a field, reads as the defaults.

use serde::{Deserialize, Serialize};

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

/// The island sizes offered, in percent (Islet's slider ran in steps; 85 was its default).
pub const SCALES: [u8; 5] = [70, 85, 100, 115, 130];

/// The animation speeds offered, in tenths (Islet's three buttons: 1.0, 1.4 (default), 1.8).
pub const SPEEDS: [u8; 3] = [10, 14, 18];

/// The frame rates offered for a recording.
pub const FPS: [u8; 3] = [24, 30, 60];

/// How many app shortcuts the Home tab holds.
pub const HOME_APPS: usize = 6;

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
    pub recording: bool,
    pub screenshot_hotkey: String,
    pub recording_hotkey: String,
    pub record_area: RecordArea,
    pub record_fps: u8,
    pub record_cursor: bool,
    pub record_cursor_highlight: bool,
    pub record_microphone: bool,
    pub record_system_audio: bool,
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
            scale: 85,
            screen: IsletScreen::Primary,
            speed: 14,
            light: false,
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
            recording: true,
            screenshot_hotkey: String::new(),
            recording_hotkey: String::new(),
            record_area: RecordArea::Region,
            record_fps: 30,
            record_cursor: true,
            record_cursor_highlight: false,
            record_microphone: false,
            record_system_audio: true,
        }
    }
}

impl IsletSettings {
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

    #[test]
    fn an_unknown_effect_reads_as_neon() {
        let s = IsletSettings { music_effect: "disco".into(), ..Default::default() };
        assert_eq!(s.effect(), "neon");
    }
}
