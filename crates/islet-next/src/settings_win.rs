//! Standalone Settings window for Islet Next (`islet.exe --settings` or opened from tray / island).

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_islet::settings::{FPS, HOME_APPS, IsletScreen, MusicColors, RecordArea, SCALES, SPEEDS};
use rf_islet::t;
use rf_islet::ui::theme::{self, RADIUS, RADIUS_SM, WindowPalette};

use crate::config::{self, LangMode, StandaloneSettings, ThemeMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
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
    const ALL: [Section; 9] = [
        Section::General,
        Section::Island,
        Section::Home,
        Section::Music,
        Section::Clock,
        Section::Battery,
        Section::Clipboard,
        Section::Sharing,
        Section::Capture,
    ];

    fn icon(self) -> L {
        match self {
            Section::General => L::Settings,
            Section::Island => L::PanelTop,
            Section::Home => L::LayoutGrid,
            Section::Music => L::Music,
            Section::Clock => L::CloudSun,
            Section::Battery => L::Bluetooth,
            Section::Clipboard => L::ClipboardPaste,
            Section::Sharing => L::Send,
            Section::Capture => L::Camera,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Section::General => t!("General"),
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
}

struct SettingsWindowHandle(Option<AnyWindowHandle>);
impl Global for SettingsWindowHandle {}

fn mutate_settings(cx: &mut App, edit: impl FnOnce(&mut StandaloneSettings)) {
    let mut next = cx.try_global::<StandaloneSettings>().cloned().unwrap_or_else(StandaloneSettings::load);
    edit(&mut next);
    next.islet.enabled = true;
    next.apply_runtime();
    let to_save = next.clone();
    cx.set_global(next);
    crate::nearby::apply(cx);
    cx.refresh_windows();
    std::thread::spawn(move || {
        if let Err(e) = to_save.save() {
            log::warn!("islet-next: cannot save settings: {e}");
        }
        let _ = rf_win::single_instance::send_to(rf_islet::pipe::STANDALONE_APP, "reload");
    });
}

pub fn open(cx: &mut App) {
    open_section(Section::General, cx);
}

pub fn open_weather(cx: &mut App) {
    open_section(Section::General, cx);
}

pub fn open_section(section: Section, cx: &mut App) {
    if let Some(handle) = cx.try_global::<SettingsWindowHandle>().and_then(|h| h.0)
        && handle
            .update(cx, |view, _, cx| {
                if let Ok(v) = view.downcast::<SettingsWin>() {
                    v.update(cx, |this, cx| {
                        this.section = section;
                        cx.notify();
                    });
                }
            })
            .is_ok()
    {
        rf_islet::ui::raise(handle, cx);
        return;
    }

    let (w, h) = (px(820.), px(620.));
    let bounds = match cx.primary_display().map(|d| d.bounds()) {
        Some(d) => Bounds::new(point(d.origin.x + (d.size.width - w) / 2., d.origin.y + (d.size.height - h) / 2.), size(w, h)),
        None => Bounds::new(point(px(120.), px(100.)), size(w, h)),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(640.), px(480.))),
        window_background: theme::cleartype_material(WindowBackgroundAppearance::MicaBackdrop),
        focus: true,
        show: true,
        titlebar: Some(TitlebarOptions { title: Some(t!("Islet settings").into()), ..Default::default() }),
        ..Default::default()
    };
    match gpui_kit::open_window(opts, cx, move |_, cx| cx.new(|_| SettingsWin { section })) {
        Ok((handle, _)) => {
            cx.set_global(SettingsWindowHandle(Some(handle)));
            rf_islet::ui::raise(handle, cx);
        }
        Err(e) => log::warn!("islet-next: cannot open settings window: {e:#}"),
    }
}

struct SettingsWin {
    section: Section,
}

fn switch_control(id: &'static str, p: &WindowPalette, on: bool, set: fn(&mut StandaloneSettings, bool)) -> AnyElement {
    let knob = if on { p.accent_text } else { p.text_secondary };
    let track = h_flex()
        .id(id)
        .w(px(40.))
        .h(px(20.))
        .px(px(3.))
        .items_center()
        .rounded_full()
        .border_1()
        .cursor_pointer()
        .when(on, |d| d.bg(p.accent).border_color(p.accent).justify_end())
        .when(!on, |d| d.border_color(p.text_secondary).hover(|s| s.bg(p.hover)))
        .child(div().size(px(12.)).rounded_full().bg(knob))
        .on_click(move |_, _, cx| mutate_settings(cx, |s| set(s, !on)));
    h_flex()
        .gap_3()
        .items_center()
        .child(div().text_sm().text_color(p.text_secondary).child(if on { t!("On") } else { t!("Off") }))
        .child(track)
        .into_any_element()
}

fn chip_button(id: impl Into<ElementId>, p: &WindowPalette, label: impl Into<SharedString>, active: bool, on_click: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    div()
        .id(id)
        .h(px(30.))
        .px_3()
        .flex()
        .items_center()
        .rounded(RADIUS_SM)
        .border_1()
        .text_xs()
        .cursor_pointer()
        .when(active, |d| d.bg(p.accent).border_color(p.accent).text_color(p.accent_text))
        .when(!active, |d| d.bg(p.hover).border_color(p.border).text_color(p.text).hover(|s| s.bg(p.pressed)))
        .child(label.into())
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

fn choice_chips<T: Copy + PartialEq + 'static>(id_prefix: &'static str, p: &WindowPalette, current: T, options: Vec<(T, String)>, set: fn(&mut StandaloneSettings, T)) -> AnyElement {
    let mut row = h_flex().flex_wrap().gap_1p5().justify_end();
    for (i, (val, label)) in options.into_iter().enumerate() {
        let active = val == current;
        row = row.child(chip_button((id_prefix, i), p, label, active, move |_, cx| {
            mutate_settings(cx, |s| set(s, val));
        }));
    }
    row.into_any_element()
}

fn card(p: &WindowPalette, icon: L, title: &'static str, desc: Option<String>, control: AnyElement) -> AnyElement {
    v_flex()
        .w_full()
        .rounded(RADIUS)
        .bg(p.hover)
        .border_1()
        .border_color(p.border)
        .child(
            h_flex()
                .min_h(px(60.))
                .px_4()
                .py_3()
                .gap_x_4()
                .gap_y_2()
                .items_center()
                .flex_wrap()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w(px(180.))
                        .gap_4()
                        .items_center()
                        .child(Icon::new(icon).size(px(18.)).flex_shrink_0().text_color(p.text))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().text_color(p.text).child(title))
                                .when_some(desc, |d, text| d.child(div().text_xs().text_color(p.text_secondary).child(text))),
                        ),
                )
                .child(h_flex().flex_shrink_0().max_w_full().ml_auto().child(control)),
        )
        .into_any_element()
}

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
                mutate_settings(cx, move |s| {
                    if s.islet.home_apps.len() < HOME_APPS && !s.islet.home_apps.contains(&path) {
                        s.islet.home_apps.push(path);
                    }
                });
            });
        }
    })
    .detach();
}

fn edit_weather_city(current: String, window: &mut Window, cx: &mut App) {
    rf_islet::ui::prompt::ask_text(
        t!("City"),
        Some(t!("Enter a city name for weather forecasts (leave empty to clear).").to_string()),
        current,
        "Ha Noi".into(),
        t!("Save"),
        Box::new(|city, _, cx| {
            mutate_settings(cx, move |s| s.weather_city = city.trim().to_string());
        }),
        window,
        cx,
    );
}

fn edit_device_name(current: String, window: &mut Window, cx: &mut App) {
    rf_islet::ui::prompt::ask_text(
        t!("Device name"),
        Some(t!("Name shown to nearby phones and PCs (empty = computer name).").to_string()),
        current,
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into()),
        t!("Save"),
        Box::new(|name, _, cx| {
            let clean = name.trim().to_string();
            mutate_settings(cx, move |s| {
                s.nearby_name = clean.clone();
                s.islet.device_name = clean;
            });
        }),
        window,
        cx,
    );
}

impl SettingsWin {
    fn sidebar(&self, p: &WindowPalette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut col = v_flex().w(px(210.)).h_full().p_3().gap_1().border_r_1().border_color(p.divider);
        for (i, sec) in Section::ALL.into_iter().enumerate() {
            let active = self.section == sec;
            col = col.child(
                h_flex()
                    .id(("settings-nav", i))
                    .h(px(36.))
                    .px_3()
                    .gap_3()
                    .items_center()
                    .rounded(RADIUS_SM)
                    .cursor_pointer()
                    .text_sm()
                    .when(active, |d| d.bg(p.selection).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
                    .when(!active, |d| d.text_color(p.text_secondary).hover(|s| s.bg(p.hover)))
                    .child(Icon::new(sec.icon()).size(px(16.)).flex_shrink_0())
                    .child(sec.title())
                    .on_click(cx.listener(move |me, _, _, cx| {
                        me.section = sec;
                        cx.notify();
                    })),
            );
        }
        col
    }

    fn content(&self, p: &WindowPalette, s: &StandaloneSettings) -> Vec<AnyElement> {
        match self.section {
            Section::General => {
                let city_label = if s.weather_city.trim().is_empty() {
                    t!("Auto").to_string()
                } else {
                    s.weather_city.clone()
                };
                let city_now = s.weather_city.clone();
                let startup_on = s.start_with_windows || config::startup_registry_enabled();
                vec![
                    card(
                        p,
                        L::CloudSun,
                        t!("Weather city"),
                        Some(t!("City used when location is off or unavailable.").into()),
                        chip_button("gen-city", p, city_label, false, move |w, cx| edit_weather_city(city_now.clone(), w, cx)),
                    ),
                    card(
                        p,
                        L::MapPin,
                        t!("Use this PC's location"),
                        Some(t!("Windows' approximate position for weather.").into()),
                        switch_control("gen-loc", p, s.weather_location, |s, v| s.weather_location = v),
                    ),
                    card(
                        p,
                        L::Palette,
                        t!("Theme"),
                        None,
                        choice_chips(
                            "gen-theme",
                            p,
                            s.theme,
                            vec![
                                (ThemeMode::System, t!("System").into()),
                                (ThemeMode::Light, t!("Light theme").into()),
                                (ThemeMode::Dark, t!("Dark theme").into()),
                            ],
                            |s, v| s.theme = v,
                        ),
                    ),
                    card(
                        p,
                        L::Square,
                        t!("Solid background"),
                        Some(t!("Opaque fill without transparency or glass blur.").into()),
                        switch_control("gen-plain", p, s.plain_glass, |s, v| s.plain_glass = v),
                    ),
                    card(
                        p,
                        L::Globe,
                        t!("Language"),
                        None,
                        choice_chips(
                            "gen-lang",
                            p,
                            s.lang,
                            vec![
                                (LangMode::System, t!("System").into()),
                                (LangMode::Vi, "Tiếng Việt".into()),
                                (LangMode::En, "English".into()),
                            ],
                            |s, v| s.lang = v,
                        ),
                    ),
                    card(
                        p,
                        L::Power,
                        t!("Start with Windows"),
                        Some(t!("Launch Islet Next automatically when you sign in.").into()),
                        switch_control("gen-startup", p, startup_on, |s, v| {
                            s.start_with_windows = v;
                            if let Err(e) = config::apply_startup_registry(v) {
                                log::warn!("islet-next: startup registry update failed: {e}");
                            }
                        }),
                    ),
                ]
            }
            Section::Island => vec![
                card(
                    p,
                    L::Maximize2,
                    t!("Island size"),
                    Some(t!("How big the island is drawn.").into()),
                    choice_chips(
                        "islet-scale",
                        p,
                        s.islet.scale,
                        SCALES.iter().map(|&v| (v, if v == 85 { format!("{v}% ({})", t!("default")) } else { format!("{v}%") })).collect(),
                        |s, v| s.islet.scale = v,
                    ),
                ),
                card(
                    p,
                    L::Monitor,
                    t!("Screen"),
                    Some(t!("Which monitor the island stands on.").into()),
                    choice_chips(
                        "islet-screen",
                        p,
                        s.islet.screen,
                        vec![
                            (IsletScreen::Primary, t!("Main screen").into()),
                            (IsletScreen::Pointer, t!("Screen with the mouse pointer").into()),
                        ],
                        |s, v| s.islet.screen = v,
                    ),
                ),
                card(
                    p,
                    L::Zap,
                    t!("Animation speed"),
                    Some(t!("How fast the island grows and shrinks.").into()),
                    choice_chips(
                        "islet-speed",
                        p,
                        s.islet.speed,
                        SPEEDS
                            .iter()
                            .map(|&v| {
                                let x = format!("{}.{}×", v / 10, v % 10);
                                (v, if v == 14 { format!("{x} ({})", t!("default")) } else { x })
                            })
                            .collect(),
                        |s, v| s.islet.speed = v,
                    ),
                ),
                card(
                    p,
                    L::Sun,
                    t!("Light island"),
                    Some(t!("A light island instead of the dark one.").into()),
                    switch_control("islet-light", p, s.islet.light, |s, v| s.islet.light = v),
                ),
                card(
                    p,
                    L::Minimize2,
                    t!("Make way for other windows"),
                    Some(t!("When a window reaches the island (a maximised one, say), the island tucks itself up the edge of the screen. Rest the pointer on the top edge to bring it back.").into()),
                    switch_control("islet-yield", p, s.islet.yield_to_windows, |s, v| s.islet.yield_to_windows = v),
                ),
                card(
                    p,
                    L::Camera,
                    t!("Show the island in screenshots and recordings"),
                    Some(t!("For every app that captures or records the screen, screen sharing in Teams, Zoom or Meet included.").into()),
                    switch_control("islet-capture", p, s.islet.in_capture, |s, v| s.islet.in_capture = v),
                ),
                card(
                    p,
                    L::Bell,
                    t!("Notices"),
                    Some(t!("A short notice on the island when the clipboard changes (never what was copied), and when Wi-Fi or a Bluetooth device connects or disconnects.").into()),
                    switch_control("islet-notices", p, s.islet.notifications, |s, v| s.islet.notifications = v),
                ),
            ],
            Section::Home => {
                let mut apps_row = h_flex().flex_wrap().gap_1p5().justify_end().max_w(px(400.));
                for (i, path) in s.islet.home_apps.iter().enumerate() {
                    let name = std::path::Path::new(path).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
                    let gone = path.clone();
                    apps_row = apps_row.child(chip_button(("home-app-rm", i), p, format!("{name}  ×"), false, move |_, cx| {
                        let gone = gone.clone();
                        mutate_settings(cx, move |s| s.islet.home_apps.retain(|a| *a != gone));
                    }));
                }
                if s.islet.home_apps.len() < HOME_APPS {
                    apps_row = apps_row.child(chip_button("home-app-add", p, t!("Add…"), false, add_app));
                }
                vec![
                    card(
                        p,
                        L::CloudSun,
                        t!("Weather on the Home tab"),
                        Some(t!("Seven-day forecast, humidity and wind from Open-Meteo.").into()),
                        switch_control("home-weather", p, s.islet.home_weather, |s, v| s.islet.home_weather = v),
                    ),
                    card(
                        p,
                        L::LayoutGrid,
                        t!("App shortcuts"),
                        Some(t!("Up to six apps under the music card; a click starts one.").into()),
                        apps_row.into_any_element(),
                    ),
                ]
            }
            Section::Music => vec![
                card(
                    p,
                    L::Music,
                    t!("Now playing"),
                    Some(t!("The song playing in Spotify, a browser, Media Player... First click: the full player card (seekable progress, ±10 s, output device). Second click: the big island.").into()),
                    switch_control("music-on", p, s.islet.music, |s, v| s.islet.music = v),
                ),
                card(
                    p,
                    L::ScrollText,
                    t!("Lyrics"),
                    Some(t!("Synced lyrics from LRCLIB, NetEase when LRCLIB has none. Only the song's title and artist are sent.").into()),
                    switch_control("music-lyrics", p, s.islet.lyrics, |s, v| s.islet.lyrics = v),
                ),
                card(
                    p,
                    L::Palette,
                    t!("Effect colours"),
                    Some(t!("The bars, the progress bar and the bubble's ring bounce to the music's beat in these colours.").into()),
                    choice_chips(
                        "music-colors",
                        p,
                        s.islet.music_colors,
                        vec![
                            (MusicColors::Skin, t!("Windows accent colour").into()),
                            (MusicColors::Cover, t!("Follow the cover art").into()),
                        ],
                        |s, v| s.islet.music_colors = v,
                    ),
                ),
            ],
            Section::Clock => vec![
                card(
                    p,
                    L::CloudSun,
                    t!("Weather on the idle island"),
                    Some(t!("Show weather beside the clock when nothing is playing.").into()),
                    switch_control("rest-weather", p, s.islet.rest_weather, |s, v| s.islet.rest_weather = v),
                ),
                card(
                    p,
                    L::Calendar,
                    t!("Date on the idle island"),
                    Some(t!("The date beside the time, as Islet shows it.").into()),
                    switch_control("rest-date", p, s.islet.rest_date, |s, v| s.islet.rest_date = v),
                ),
                card(
                    p,
                    L::Clock,
                    t!("24-hour time"),
                    Some(t!("07:40 and 05/12/2026, as Islet. Off: the time and date as Windows writes them.").into()),
                    switch_control("clock-24h", p, s.islet.clock_24h, |s, v| s.islet.clock_24h = v),
                ),
            ],
            Section::Battery => vec![
                card(
                    p,
                    L::Bluetooth,
                    t!("Bluetooth device batteries"),
                    Some(t!("A bubble when headphones or a mouse connect or disconnect, with their battery.").into()),
                    switch_control("bat-bt", p, s.islet.device_batteries, |s, v| s.islet.device_batteries = v),
                ),
                card(
                    p,
                    L::BatteryLow,
                    t!("Low battery card"),
                    Some(t!("A card at 15 % for this PC and for Bluetooth devices.").into()),
                    switch_control("bat-low", p, s.islet.low_battery, |s, v| s.islet.low_battery = v),
                ),
            ],
            Section::Clipboard => vec![
                card(
                    p,
                    L::ClipboardPaste,
                    t!("Clipboard history"),
                    Some(t!("Text, pictures and files you copy, kept in memory; only the ones you pin are saved. Password managers are left out.").into()),
                    switch_control("clip-history", p, s.islet.clipboard, |s, v| s.islet.clipboard = v),
                ),
                card(
                    p,
                    L::MousePointerClick,
                    t!("Quick paste"),
                    Some(t!("Hold the middle button (or Ctrl + left click in a text box) half a second to paste a pinned or just-copied text.").into()),
                    switch_control("clip-qp", p, s.islet.quick_paste, |s, v| s.islet.quick_paste = v),
                ),
            ],
            Section::Sharing => {
                let dev_name = if !s.nearby_name.trim().is_empty() {
                    s.nearby_name.clone()
                } else if !s.islet.device_name.trim().is_empty() {
                    s.islet.device_name.clone()
                } else {
                    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into())
                };
                let cur_name = if !s.nearby_name.trim().is_empty() { s.nearby_name.clone() } else { s.islet.device_name.clone() };
                vec![
                    card(
                        p,
                        L::Send,
                        t!("LAN file sharing"),
                        Some(t!("Send and receive files over Wi-Fi with nearby phones or PCs.").into()),
                        switch_control("share-nearby", p, s.nearby_enabled, |s, v| s.nearby_enabled = v),
                    ),
                    card(
                        p,
                        L::Check,
                        t!("Auto-accept from trusted devices"),
                        Some(t!("Incoming files from paired devices save straight to Downloads.").into()),
                        switch_control("share-auto", p, s.nearby_auto_accept_trusted, |s, v| s.nearby_auto_accept_trusted = v),
                    ),
                    card(
                        p,
                        L::Monitor,
                        t!("Device name"),
                        Some(t!("Name shown on the local network.").into()),
                        chip_button("share-name", p, dev_name, false, move |w, cx| edit_device_name(cur_name.clone(), w, cx)),
                    ),
                ]
            }
            Section::Capture => vec![
                card(
                    p,
                    L::Crop,
                    t!("Screenshot"),
                    Some(t!("Annotate with a pen, arrows, rectangles, a highlighter or text. Everything stays on this PC.").into()),
                    switch_control("cap-shot", p, s.islet.screenshot, |s, v| s.islet.screenshot = v),
                ),
                card(
                    p,
                    L::Video,
                    t!("Screen recording"),
                    Some(t!("A short setup on the island, a 3-second countdown, then a timer with pause, stop and mute. While recording: one main island and at most two bubbles.").into()),
                    switch_control("cap-rec", p, s.islet.recording, |s, v| s.islet.recording = v),
                ),
                card(
                    p,
                    L::Square,
                    t!("What to record"),
                    Some(t!("A region or the whole screen.").into()),
                    choice_chips(
                        "cap-area",
                        p,
                        s.islet.record_area,
                        vec![
                            (RecordArea::Region, t!("A region I drag").into()),
                            (RecordArea::Screen, t!("The whole screen").into()),
                        ],
                        |s, v| s.islet.record_area = v,
                    ),
                ),
                card(
                    p,
                    L::Gauge,
                    t!("Frame rate"),
                    Some(t!("Frames per second of the video.").into()),
                    choice_chips(
                        "cap-fps",
                        p,
                        s.islet.record_fps,
                        FPS.iter().map(|&v| (v, format!("{v} fps"))).collect(),
                        |s, v| s.islet.record_fps = v,
                    ),
                ),
                card(
                    p,
                    L::MousePointer,
                    t!("Record the mouse pointer"),
                    Some(t!("The pointer is drawn into the video.").into()),
                    switch_control("cap-cursor", p, s.islet.record_cursor, |s, v| s.islet.record_cursor = v),
                ),
                card(
                    p,
                    L::Crosshair,
                    t!("Highlight the pointer"),
                    Some(t!("A ring around the pointer and its clicks.").into()),
                    switch_control("cap-hl", p, s.islet.record_cursor_highlight, |s, v| s.islet.record_cursor_highlight = v),
                ),
                card(
                    p,
                    L::Mic,
                    t!("Record the microphone"),
                    Some(t!("Your voice from the default microphone.").into()),
                    switch_control("cap-mic", p, s.islet.record_microphone, |s, v| s.islet.record_microphone = v),
                ),
                card(
                    p,
                    L::Volume2,
                    t!("Record the system sound"),
                    Some(t!("What the speakers play.").into()),
                    switch_control("cap-sys", p, s.islet.record_system_audio, |s, v| s.islet.record_system_audio = v),
                ),
            ],
        }
    }
}

impl Render for SettingsWin {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = WindowPalette::for_window(window);
        let s = cx.try_global::<StandaloneSettings>().cloned().unwrap_or_else(StandaloneSettings::load);
        h_flex()
            .size_full()
            .bg(p.window_bg)
            .text_color(p.text)
            .child(self.sidebar(&p, cx))
            .child(
                v_flex()
                    .id("settings-scroll")
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .bg(p.content_bg)
                    .overflow_y_scroll()
                    .p(px(24.))
                    .gap(px(10.))
                    .child(div().pb_2().text_lg().font_weight(FontWeight::SEMIBOLD).child(self.section.title()))
                    .children(self.content(&p, &s)),
            )
    }
}
