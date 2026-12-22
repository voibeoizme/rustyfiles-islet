//! Settings › Islet: the island's settings, on a page of their own right under Dock, built the way the Desktop page is
//! (`desktop_page.rs`): ONE list, [`entries`], that the page draws and the Settings search reads.
//!
//! The texts are written in English here (this build's own strings; upstream writes Turkish): English is the key, `locales/vi.json`
//! has the Vietnamese, and any other language falls back to the English key.

use gpui_kit::assets::IconName as L;
use gpui_kit::*;

use super::settings::{FPS, HOME_APPS, IdleLayout, IsletScreen, MusicColors, RecordArea, SPEEDS};
use crate::settings::Settings;
use crate::settings_view::{card_body, dropdown, section, shell, sw};
use crate::t;
use crate::theme::Palette;

/// The groups of the page, in the order they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Island,
    Home,
    Music,
    Clock,
    Battery,
    Clipboard,
    Sharing,
    Capture,
}

impl Section {
    pub(crate) const ALL: [Section; 8] = [Section::Island, Section::Home, Section::Music, Section::Clock, Section::Battery, Section::Clipboard, Section::Sharing, Section::Capture];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Section::Island => t!("ISLAND"),
            Section::Home => t!("HOME TAB"),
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
            Section::Home => t!("Works now: the big island opens on Home, as Islet's. The music card (play goes on with the last song even when nothing plays), the weather with seven days or the lyrics, and your app shortcuts."),
            Section::Music => t!("Works now. The bars and the progress bar bounce to the music's beat."),
            Section::Clock => t!("Works now. The weather is that of the city set in Settings › Dock (or of this PC's position when that is on there). Right-click the island for the clock card: timer and stopwatch."),
            Section::Battery => t!("The device batteries tab shows battery levels. A low battery alert appears at 15%."),
            Section::Sharing => t!("Works now: drag files onto the island to send them to a phone or PC that has Islet open on the same Wi-Fi; what they send you shows on the island to accept or decline, and goes to Downloads. The first time, let rustyfiles through the Windows firewall (private networks)."),
            Section::Clipboard => t!("Works now: right-click the island (or click it with nothing playing) for the clock card. Its Clipboard tab lists what you copied (click a row to copy it again, pin what you want to keep); its Notes tab holds quick notes written on the island. Quick paste: hold the middle button half a second in a text box."),
            Section::Capture => if crate::i18n::active().code() == "vi" { "Dùng nút máy ảnh trên đảo hoặc phím tắt để chụp. Video được lưu trong Videos › Islet." } else { t!("Use the camera on the island or a shortcut. Recordings go to Videos › Islet.") },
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

fn capture_key(id: &'static str, p: &Palette, s: &Settings, recording: bool) -> AnyElement {
    let (title, key, other) = if recording {
        (t!("Screen recording shortcut"), &s.islet.recording_hotkey, &s.islet.screenshot_hotkey)
    } else {
        (t!("Screenshot shortcut"), &s.islet.screenshot_hotkey, &s.islet.recording_hotkey)
    };
    let label = if key.is_empty() { t!("Set shortcut").to_owned() } else { key.clone() };
    let (key, other) = (key.clone(), other.clone());
    crate::settings_view::button(id, p, label, move |window, cx| {
        rf_islet::ui::prompt::capture_shortcut(title, key.clone(), other.clone(), Box::new(move |key, cx| {
            crate::settings::update(cx, |s| {
                if recording {
                    s.islet.recording_hotkey = key;
                } else {
                    s.islet.screenshot_hotkey = key;
                }
            });
        }), window, cx);
    })
}

fn theme_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let choices = crate::settings::SurfaceTheme::choices(crate::i18n::active().code() == "vi", false);
    dropdown(id, p, s.islet.surface_theme(), choices, |s, v| s.islet.theme = Some(v))
}

fn idle_layout_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    dropdown(id, p, s.islet.idle_layout, IdleLayout::choices(), |s, v| s.islet.idle_layout = v)
}

fn scale_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    rf_islet::scale_slider::slider(id, s.islet.scale, p.accent, p.border, |v, cx| {
        if cx.global::<Settings>().islet.scale != v {
            crate::settings::update_live(cx, |s| s.islet.scale = v);
        }
    })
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

fn fps_choice(id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    let labels = FPS.iter().map(|&v| (v, format!("{v} fps"))).collect();
    dropdown(id, p, s.islet.record_fps, labels, |s, v| s.islet.record_fps = v)
}

/// The Home tab's shortcuts: one chip each (× takes it away), then "Add…" (a program, a shortcut or a link).
fn apps_choice(_id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    use crate::settings_view::button;
    let mut row = div().flex().flex_wrap().items_center().gap_2().max_w(px(420.));
    for (i, path) in s.islet.home_apps.iter().enumerate() {
        let name = std::path::Path::new(path).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
        let gone = path.clone();
        row = row.child(button(("islet-home-app-remove", i), p, format!("{name}  ×"), move |_, cx| {
            let gone = gone.clone();
            crate::settings::update(cx, move |s| s.islet.home_apps.retain(|a| *a != gone));
        }));
    }
    if s.islet.home_apps.len() < HOME_APPS {
        row = row.child(button("islet-home-app-add", p, t!("Add…"), |window, cx| add_app(window, cx)));
    }
    row.into_any_element()
}

/// Asks for a program, a shortcut or a link, and adds it to the Home tab.
fn add_app(_window: &mut Window, cx: &mut App) {
    let (send, receive) = futures::channel::oneshot::channel();
    let title = t!("Choose an app");
    let files = t!("Apps and shortcuts");
    rf_win::sta::run(move |owner| {
        let _ = send.send(rf_win::dialogs::pick(owner, title, rf_win::dialogs::Pick::File { filters: &[(files, "*.exe;*.lnk;*.url;*.appref-ms")] }));
    });
    cx.spawn(async move |cx| {
        if let Ok(Some(path)) = receive.await {
            let path = path.to_string_lossy().into_owned();
            cx.update(|cx| {
                crate::settings::update(cx, move |s| {
                    if s.islet.home_apps.len() < HOME_APPS && !s.islet.home_apps.contains(&path) {
                        s.islet.home_apps.push(path);
                    }
                })
            });
        }
    })
    .detach();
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
            t!("Islet shows alerts while running. Turning it off sends alerts back to the Dock."),
            Switch(|s| s.islet.enabled, Settings::set_islet_enabled),
        ),
        e("islet-flash_volume", Island, L::Volume2, t!("Quick alerts"), t!("Islet or the Dock handles volume keys. Turn this off to leave them to Windows when Explorer is running."),
            Switch(|s| s.islet.flash_volume, |s, v| s.islet.flash_volume = v)),
        e("islet-flash_brightness", Island, L::Sun, t!("Brightness"), t!("Show changes to the laptop display brightness."),
            Switch(|s| s.islet.flash_brightness, |s, v| s.islet.flash_brightness = v)),
        e("islet-flash_battery", Island, L::Bluetooth, t!("Battery alerts"), t!("Show charger changes and the battery of newly connected devices."),
            Switch(|s| s.islet.flash_battery, |s, v| s.islet.flash_battery = v)),
        e("islet-scroll_adjust", Island, L::Maximize2, t!("Scroll on the island"), t!("Scroll to change volume. Hold Ctrl and scroll to change brightness."),
            Switch(|s| s.islet.scroll_adjust, |s, v| s.islet.scroll_adjust = v)),
        e("islet-scale", Island, L::Maximize2, t!("Island size"), t!("80-115% in 5% steps. Double-click the slider to reset to 85%."), Choice(scale_choice)),
        e("islet-screen", Island, L::Monitor, t!("Screen"), t!("Which monitor the island stands on."), Choice(screen_choice)),
        e("islet-speed", Island, L::Zap, t!("Animation speed"), t!("How fast the island grows and shrinks."), Choice(speed_choice)),
        e("islet-theme", Island, L::Palette,
            if crate::i18n::active().code() == "vi" { "Giao diện đảo" } else { t!("Ada teması") },
            if crate::i18n::active().code() == "vi" { "Chế độ tự động đổi sáng tối theo nền." } else { t!("Otomatik mod arka plana uyum sağlar.") },
            Choice(theme_choice)),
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
            "islet-home-weather",
            Home,
            L::CloudSun,
            t!("Weather on the Home tab"),
            t!("The weather of the city set on the Dock page (or of where you are), with how it feels, seven days, the humidity and the wind, from Open-Meteo (free). Only the city or the position is sent."),
            Switch(|s| s.islet.home_weather, |s, v| s.islet.home_weather = v),
        ),
        e("islet-home-apps", Home, L::LayoutGrid, t!("App shortcuts"), t!("Up to six apps under the music card; a click starts one."), Choice(apps_choice)),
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
        e("islet-idle-layout", Clock, L::Clock, t!("Idle layout"), t!("Separate the battery or both weather and battery when available. Enable them below."), Choice(idle_layout_choice)),
        e("islet-idle", Clock, L::Clock, t!("Idle island"), t!("Choose what to show and use the arrows to change the order."), Choice(idle_controls)),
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
            t!("Hold the middle button (or Ctrl + left click in a text box) half a second to paste a pinned or just-copied text."),
            Switch(|s| s.islet.quick_paste, |s, v| s.islet.quick_paste = v),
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
            "islet-screenshot",
            Capture,
            L::Crop,
            t!("Screenshot"),
            t!("Annotate with a pen, arrows, rectangles, a highlighter or text. Everything stays on this PC."),
            Switch(|s| s.islet.screenshot, |s, v| s.islet.screenshot = v),
        ),
        e("islet-shot-edit_first", Capture, L::Pen,
            if crate::i18n::active().code() == "vi" { "Chỉnh sửa trước khi sao chép" } else { t!("Edit before copying") },
            if crate::i18n::active().code() == "vi" { "Vẽ hoặc khảm điểm ảnh rồi nhấn Enter hoặc Ctrl+C. Nhấn Esc để hủy." } else { t!("Draw or pixelate, then press Enter or Ctrl+C. Esc cancels.") },
            Switch(|s| s.islet.screenshot_edit_first, |s, v| s.islet.screenshot_edit_first = v)),
        e("islet-shot-autosave", Capture, L::Save,
            if crate::i18n::active().code() == "vi" { "Tự động lưu ảnh chụp" } else { t!("Save screenshots automatically") },
            if crate::i18n::active().code() == "vi" { "Lưu vào Pictures › Screenshots. Tắt để tự lưu từng ảnh từ thẻ trên đảo." } else { t!("Save to Pictures › Screenshots. Turn off to save manually from the island.") },
            Switch(|s| s.islet.screenshot_autosave, |s, v| s.islet.screenshot_autosave = v)),
        e(
            "islet-recording",
            Capture,
            L::Video,
            t!("Screen recording"),
            t!("A short setup on the island, a 3-second countdown, then a timer with pause, stop and mute. While recording: one main island and at most two bubbles."),
            Switch(|s| s.islet.recording, |s, v| s.islet.recording = v),
        ),
        e("islet-shot-hotkey", Capture, L::Crop, t!("Screenshot shortcut"), t!("Open the screenshot picker from any app."), Choice(|id, p, s| capture_key(id, p, s, false))),
        e("islet-record-hotkey", Capture, L::Video, t!("Screen recording shortcut"), t!("Start or stop screen recording from any app."), Choice(|id, p, s| capture_key(id, p, s, true))),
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

fn idle_controls(_id: &'static str, p: &Palette, s: &Settings) -> AnyElement {
    use rf_islet::{rest, ui::prompt};
    use crate::settings_view::button;
    let mut rows = div().flex().flex_col().gap_2();
    for (index, entry) in s.islet.rest_list().iter().enumerate() {
        let Some(item) = rest::RestItem::from_id(&entry.id) else { continue };
        let change = move |s: &mut Settings, delta| {
            let list = s.islet.rest_list();
            s.islet.rest_items = Some(if delta == 0 { rest::toggled(&list, item.id()) } else { rest::moved(&list, item.id(), delta) });
        };
        rows = rows.child(div().flex().gap_2().items_center()
            .child(div().flex_1().text_sm().child(item.title()))
            .child(crate::settings_view::switch(("idle-on", index), p, entry.on, move |_, cx| crate::settings::update(cx, |s| change(s, 0))))
            .child(button(("idle-up", index), p, "↑", move |_, cx| crate::settings::update(cx, |s| change(s, -1))))
            .child(button(("idle-down", index), p, "↓", move |_, cx| crate::settings::update(cx, |s| change(s, 1)))));
    }
    let text = s.islet.rest_text.clone();
    let name = s.islet.countdown_name.clone();
    let date = s.islet.countdown_date.clone();
    rows.child(div().flex().gap_2()
        .child(button("edit-idle", p, t!("Edit custom text"), move |window, cx| {
            prompt::edit_idle_text(text.clone(), window, cx, |value, cx| crate::settings::update(cx, |s| s.islet.rest_text = value));
        }))
        .child(button("clear-idle", p, t!("Clear"), |_, cx| crate::settings::update(cx, |s| s.islet.rest_text.clear()))))
        .child(div().flex().gap_2()
            .child(button("edit-count", p, t!("Set countdown"), move |window, cx| {
                prompt::edit_countdown(name.clone(), date.clone(), window, cx, |name, date, cx| crate::settings::update(cx, |s| {
                    s.islet.countdown_name = name;
                    s.islet.countdown_date = date;
                }));
            }))
            .child(button("clear-count", p, t!("Clear"), |_, cx| crate::settings::update(cx, |s| {
                s.islet.countdown_name.clear();
                s.islet.countdown_date.clear();
            }))))
        .into_any_element()
}
