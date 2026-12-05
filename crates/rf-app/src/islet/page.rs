//! Settings › Islet: the island's settings, on a page of their own right under Dock, built the way the Desktop page is
//! (`desktop_page.rs`): ONE list, [`entries`], that the page draws and the Settings search reads.
//!
//! The texts are written in English here (this build's own strings; upstream writes Turkish): English is the key, `locales/vi.json`
//! has the Vietnamese, and any other language falls back to the English key.

use gpui_kit::assets::IconName as L;
use gpui_kit::*;

use super::settings::{FPS, IsletScreen, MusicColors, RecordArea, SCALES, SPEEDS};
use crate::settings::Settings;
use crate::settings_view::{button, card_body, dropdown, section, shell, sw};
use crate::t;
use crate::theme::Palette;

/// The groups of the page, in the order they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Island,
    Music,
    Clock,
    Battery,
    Clipboard,
    Sharing,
    Capture,
}

impl Section {
    pub(crate) const ALL: [Section; 7] = [Section::Island, Section::Music, Section::Clock, Section::Battery, Section::Clipboard, Section::Sharing, Section::Capture];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Section::Island => t!("ISLAND"),
            Section::Music => t!("MUSIC"),
            Section::Clock => t!("CLOCK AND WEATHER"),
            Section::Battery => t!("BATTERY AND BLUETOOTH"),
            Section::Clipboard => t!("CLIPBOARD"),
            Section::Sharing => t!("FILE SHARING"),
            Section::Capture => t!("SCREENSHOTS AND RECORDING"),
        }
    }

    /// When the section's settings start to do something (the plan's stages).
    pub(crate) fn arrives(self) -> &'static str {
        match self {
            Section::Island => t!("Size, screen, speed and the light island work now; a full-screen program always hides the island. The other switches here work as their parts arrive."),
            Section::Music => t!("Works now. The bars and the progress bar bounce to the music's beat."),
            Section::Clock => t!("Works now. The weather is that of the city set in Settings › Dock (or of this PC's position when that is on there). Right-click the island for the clock card: timer and stopwatch."),
            Section::Battery => t!("Works now: the clock card shows the batteries, and a card comes up once when one goes down to 15 %."),
            Section::Sharing => t!("Works now: drag files onto the island to send them to a phone or PC that has Islet open on the same Wi-Fi; what they send you shows on the island to accept or decline, and goes to Downloads. The first time, let rustyfiles through the Windows firewall (private networks)."),
            Section::Clipboard => t!("Works now: right-click the island (or click it with nothing playing) for the clock card. Its Clipboard tab lists what you copied (click a row to copy it again, pin what you want to keep); its Notes tab holds quick notes written on the island. Quick paste: hold the middle button half a second in a text box."),
            Section::Capture => t!("Works now: the camera and video buttons at the top of the clock card. A screenshot is copied and saved in Pictures › Screenshots; mark it up, send it or show it from its card. A recording goes to Videos › Islet as an MP4; the island is never in the video."),
        }
    }
}

/// The control of an entry.
#[derive(Clone, Copy)]
pub(crate) enum Control {
    /// On or off.
    Switch(fn(&Settings) -> bool, fn(&mut Settings, bool)),
    /// A choice drawn by its own function.
    Choice(fn(&'static str, &Palette, &Settings) -> AnyElement),
}

/// One setting of the page.
#[derive(Clone, Copy)]
pub(crate) struct Entry {
    pub id: &'static str,
    pub section: Section,
    pub icon: L,
    pub title: &'static str,
    pub desc: &'static str,
    pub control: Control,
}

/// The intro at the top of the page.
pub(crate) fn intro() -> &'static str {
    t!("Islet is the dynamic island at the top of the screen: the song playing, timers and alarms, batteries, the clipboard and file sharing. It is being brought over from the Islet app step by step: the settings are saved now and take effect as each part arrives.")
}

fn scale_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let labels = SCALES.iter().map(|&v| (v, if v == 85 { format!("{v} % ({})", t!("default")) } else { format!("{v} %") })).collect();
    dropdown(id, p, s.islet.scale, labels, |s, v| s.islet.scale = v)
}

fn screen_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let labels = vec![(IsletScreen::Primary, t!("Main screen").to_string()), (IsletScreen::Pointer, t!("Screen with the mouse pointer").to_string())];
    dropdown(id, p, s.islet.screen, labels, |s, v| s.islet.screen = v)
}

fn speed_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let labels = SPEEDS
        .iter()
        .map(|&v| {
            let x = format!("{}.{}×", v / 10, v % 10);
            (v, if v == 14 { format!("{x} ({})", t!("default")) } else { x })
        })
        .collect();
    dropdown(id, p, s.islet.speed, labels, |s, v| s.islet.speed = v)
}

fn colors_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let labels = vec![(MusicColors::Skin, t!("Windows accent colour").to_string()), (MusicColors::Cover, t!("Follow the cover art").to_string())];
    dropdown(id, p, s.islet.music_colors, labels, |s, v| s.islet.music_colors = v)
}

fn area_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let labels = vec![(RecordArea::Region, t!("A region I drag").to_string()), (RecordArea::Screen, t!("The whole screen").to_string())];
    dropdown(id, p, s.islet.record_area, labels, |s, v| s.islet.record_area = v)
}

/// The name other devices see: the computer's, or one typed in a small window.
fn name_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let now = s.islet.device_name.trim().to_string();
    let shown = if now.is_empty() { super::share::computer_name() } else { now.clone() };
    gpui_kit::component::h_flex()
        .gap_2()
        .items_center()
        .child(div().text_sm().child(shown))
        .child(button(id, p, t!("Change…"), move |window, cx| {
            let ok = crate::prompt::Button::new(t!("Save"), crate::prompt::Kind::Primary, |text, _, cx| {
                let text = text.unwrap_or_default().trim().chars().take(40).collect::<String>();
                crate::settings::update(cx, |s| s.islet.device_name = text);
                Ok(())
            });
            crate::prompt::show(t!("Device name"), Some(t!("Leave it empty to use the computer's name.").to_string()), Some((now.clone(), super::share::computer_name())), vec![ok, crate::prompt::Button::cancel()], window, cx);
        }))
        .into_any_element()
}

fn fps_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let labels = FPS.iter().map(|&v| (v, format!("{v} fps"))).collect();
    dropdown(id, p, s.islet.record_fps, labels, |s, v| s.islet.record_fps = v)
}

/// Every setting of the page, in the order of the page.
pub(crate) fn entries() -> Vec<Entry> {
    use Control::{Choice, Switch};
    use Section::*;
    fn e(id: &'static str, section: Section, icon: L, title: &'static str, desc: &'static str, control: Control) -> Entry {
        Entry { id, section, icon, title, desc, control }
    }
    vec![
        e(
            "islet-enabled",
            Island,
            L::PanelTop,
            t!("Show the island"),
            t!("The one switch: while it is off nothing of Islet runs."),
            Switch(|s| s.islet.enabled, |s, v| s.islet.enabled = v),
        ),
        e("islet-scale", Island, L::Maximize2, t!("Island size"), t!("How big the island is drawn."), Choice(scale_choice)),
        e("islet-screen", Island, L::Monitor, t!("Screen"), t!("Which monitor the island stands on."), Choice(screen_choice)),
        e("islet-speed", Island, L::Zap, t!("Animation speed"), t!("How fast the island grows and shrinks."), Choice(speed_choice)),
        e("islet-light", Island, L::Sun, t!("Light island"), t!("A light island instead of the dark one."), Switch(|s| s.islet.light, |s, v| s.islet.light = v)),
        e(
            "islet-yield",
            Island,
            L::Minimize2,
            t!("Make way for other windows"),
            t!("When a window reaches the island (a maximised one, say), the island tucks itself up the edge of the screen. Rest the pointer on the top edge to bring it back."),
            Switch(|s| s.islet.yield_to_windows, |s, v| s.islet.yield_to_windows = v),
        ),
        e(
            "islet-in-capture",
            Island,
            L::Camera,
            t!("Show the island in screenshots and recordings"),
            t!("For every app that captures or records the screen, screen sharing in Teams, Zoom or Meet included."),
            Switch(|s| s.islet.in_capture, |s, v| s.islet.in_capture = v),
        ),
        e(
            "islet-notifications",
            Island,
            L::Bell,
            t!("Notices"),
            t!("A short notice on the island when the clipboard changes (never what was copied), and when Wi-Fi or a Bluetooth device connects or disconnects."),
            Switch(|s| s.islet.notifications, |s, v| s.islet.notifications = v),
        ),
        e(
            "islet-music",
            Music,
            L::Music,
            t!("Now playing"),
            t!("The song playing in Spotify, a browser, Media Player... First click: the full player card (seekable progress, ±10 s, output device). Second click: the big island."),
            Switch(|s| s.islet.music, |s, v| s.islet.music = v),
        ),
        e(
            "islet-lyrics",
            Music,
            L::ScrollText,
            t!("Lyrics"),
            t!("Synced lyrics from LRCLIB, NetEase when LRCLIB has none. Only the song's title and artist are sent."),
            Switch(|s| s.islet.lyrics, |s, v| s.islet.lyrics = v),
        ),
        e(
            "islet-music-colors",
            Music,
            L::Palette,
            t!("Effect colours"),
            t!("The bars, the progress bar and the bubble's ring bounce to the music's beat in these colours."),
            Choice(colors_choice),
        ),
        e(
            "islet-rest-weather",
            Clock,
            L::CloudSun,
            t!("Weather on the idle island"),
            t!("With nothing playing, the island shows the weather of the city set on the Dock page, or of where you are when no city is set."),
            Switch(|s| s.islet.rest_weather, |s, v| s.islet.rest_weather = v),
        ),
        e(
            "islet-rest-date",
            Clock,
            L::Calendar,
            t!("Date on the idle island"),
            t!("The date beside the time, as Islet shows it."),
            Switch(|s| s.islet.rest_date, |s, v| s.islet.rest_date = v),
        ),
        e(
            "islet-clock-24h",
            Clock,
            L::Clock,
            t!("24-hour time"),
            t!("07:40 and 05/12/2026, as Islet. Off: the time and date as Windows writes them."),
            Switch(|s| s.islet.clock_24h, |s, v| s.islet.clock_24h = v),
        ),
        e(
            "islet-device-batteries",
            Battery,
            L::Bluetooth,
            t!("Bluetooth device batteries"),
            t!("A bubble when headphones or a mouse connect or disconnect, with their battery."),
            Switch(|s| s.islet.device_batteries, |s, v| s.islet.device_batteries = v),
        ),
        e(
            "islet-low-battery",
            Battery,
            L::BatteryLow,
            t!("Low battery card"),
            t!("A card at 15 % for this PC and for Bluetooth devices."),
            Switch(|s| s.islet.low_battery, |s, v| s.islet.low_battery = v),
        ),
        e(
            "islet-clipboard",
            Clipboard,
            L::ClipboardPaste,
            t!("Clipboard history"),
            t!("Text, pictures and files you copy, kept in memory; only the ones you pin are saved. Password managers are left out."),
            Switch(|s| s.islet.clipboard, |s, v| s.islet.clipboard = v),
        ),
        e(
            "islet-quick-paste",
            Clipboard,
            L::MousePointerClick,
            t!("Quick paste"),
            t!("Hold the middle button (or Ctrl + left click) half a second to paste a pinned or just-copied text."),
            Switch(|s| s.islet.quick_paste, |s, v| s.islet.quick_paste = v),
        ),
        e(
            "islet-lan-receive",
            Sharing,
            L::Download,
            t!("Receive files on the network"),
            t!("Other computers and phones on the same Wi-Fi can send you files. You choose to take each one."),
            Switch(|s| s.islet.lan_receive, |s, v| s.islet.lan_receive = v),
        ),
        e(
            "islet-downloads",
            Sharing,
            L::FileDown,
            t!("Download progress"),
            t!("While HyperDownload downloads, the island shows the file, the percent and the size done of the whole, and says when it ends. Beside music or a timer it waits in a bubble."),
            Switch(|s| s.islet.downloads, |s, v| s.islet.downloads = v),
        ),
        e(
            "islet-device-name",
            Sharing,
            L::Monitor,
            t!("This PC's name"),
            t!("What phones and other PCs see when they send you files or you send them some."),
            Choice(name_choice),
        ),
        e(
            "islet-screenshot",
            Capture,
            L::Crop,
            t!("Screenshot"),
            t!("Annotate with a pen, arrows, rectangles, a highlighter or text. Everything stays on this PC."),
            Switch(|s| s.islet.screenshot, |s, v| s.islet.screenshot = v),
        ),
        e(
            "islet-recording",
            Capture,
            L::Video,
            t!("Screen recording"),
            t!("A short setup on the island, a 3-second countdown, then a timer with pause, stop and mute. While recording: one main island and at most two bubbles."),
            Switch(|s| s.islet.recording, |s, v| s.islet.recording = v),
        ),
        e("islet-record-area", Capture, L::Square, t!("What to record"), t!("A region or the whole screen."), Choice(area_choice)),
        e("islet-record-fps", Capture, L::Gauge, t!("Frame rate"), t!("Frames per second of the video."), Choice(fps_choice)),
        e(
            "islet-record-cursor",
            Capture,
            L::MousePointer,
            t!("Record the mouse pointer"),
            t!("The pointer is drawn into the video."),
            Switch(|s| s.islet.record_cursor, |s, v| s.islet.record_cursor = v),
        ),
        e(
            "islet-record-highlight",
            Capture,
            L::Crosshair,
            t!("Highlight the pointer"),
            t!("A ring around the pointer and its clicks."),
            Switch(|s| s.islet.record_cursor_highlight, |s, v| s.islet.record_cursor_highlight = v),
        ),
        e(
            "islet-record-mic",
            Capture,
            L::Mic,
            t!("Record the microphone"),
            t!("Your voice from the default microphone."),
            Switch(|s| s.islet.record_microphone, |s, v| s.islet.record_microphone = v),
        ),
        e(
            "islet-record-audio",
            Capture,
            L::Volume2,
            t!("Record the system sound"),
            t!("What the speakers play."),
            Switch(|s| s.islet.record_system_audio, |s, v| s.islet.record_system_audio = v),
        ),
    ]
}

/// The entries of each section, in the order of the page.
pub(crate) fn grouped(all: &[Entry]) -> Vec<(Section, Vec<Entry>)> {
    Section::ALL.iter().map(|&sec| (sec, all.iter().copied().filter(|e| e.section == sec).collect::<Vec<_>>())).filter(|(_, v)| !v.is_empty()).collect()
}

// ---------------------------------------------------------------- the page

pub(crate) fn page(p: &Palette, s: &Settings) -> Vec<AnyElement> {
    let text = |t: &'static str| div().pb_1().text_sm().text_color(p.text_secondary).child(t).into_any_element();
    let mut out: Vec<AnyElement> = vec![text(intro())];
    for (sec, rows) in grouped(&entries()) {
        out.push(section(p, sec.title()));
        out.push(div().pb_1().text_xs().text_color(p.text_secondary).child(sec.arrives()).into_any_element());
        for e in rows {
            out.push(row(p, s, &e));
        }
    }
    out
}

fn row(p: &Palette, s: &Settings, e: &Entry) -> AnyElement {
    let control = match e.control {
        Control::Switch(get, set) => sw(e.id, p, get(s), set),
        Control::Choice(draw) => draw(e.id, p, s),
    };
    // (the card notes its title and description for the Settings search)
    shell(p).child(card_body(p, e.icon, e.title.into(), Some(e.desc.into()), Some(control))).into_any_element()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Control, entries};
    use crate::settings::Settings;

    #[test]
    fn ids_and_titles_are_unique() {
        let all = entries();
        let ids: HashSet<_> = all.iter().map(|e| e.id).collect();
        let titles: HashSet<_> = all.iter().map(|e| e.title).collect();
        assert_eq!(ids.len(), all.len());
        assert_eq!(titles.len(), all.len());
    }

    #[test]
    fn every_switch_changes_only_the_islet_table() {
        let before = serde_json::to_value(Settings::default()).unwrap();
        for e in entries() {
            let Control::Switch(get, set) = e.control else { continue };
            let mut s = Settings::default();
            let now = get(&s);
            set(&mut s, !now);
            assert_eq!(get(&s), !now, "{}", e.id);
            let mut after = serde_json::to_value(&s).unwrap();
            assert_ne!(before["islet"], after["islet"], "{}", e.id);
            after["islet"] = before["islet"].clone();
            assert_eq!(before, after, "{} changed something outside [islet]", e.id);
        }
    }

    #[test]
    fn the_island_is_off_by_default_and_first_on_the_page() {
        assert!(!Settings::default().islet.enabled);
        assert_eq!(entries()[0].id, "islet-enabled");
    }
}
