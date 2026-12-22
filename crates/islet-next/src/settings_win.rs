//! Standalone Settings window for Islet Next (`islet.exe --settings` or opened from tray / island).

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_islet::settings::{FPS, HOME_APPS, IdleLayout, IsletScreen, MusicColors, RecordArea, SPEEDS};
use rf_islet::t;
use rf_islet::ui::theme::{self, RADIUS, RADIUS_SM, WindowPalette};

use crate::config::{self, LangMode, StandaloneSettings, Material, ThemeMode};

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

    fn nav_label(self) -> &'static str {
        match self {
            Section::General => t!("General"),
            Section::Island => t!("Island"),
            Section::Home => t!("Home"),
            Section::Music => t!("Music"),
            Section::Clock => t!("Clock & Weather"),
            Section::Battery => t!("Battery & Bluetooth"),
            Section::Clipboard => t!("Clipboard"),
            Section::Sharing => t!("File sharing"),
            Section::Capture => t!("Screenshots & Recording"),
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Section::General => t!("Appearance, language, weather source, and Windows startup."),
            Section::Island => t!("Size, screen placement, motion speed, and visibility behaviour."),
            Section::Home => t!("Weather card and app shortcuts inside the expanded Home tab."),
            Section::Music => t!("Media playback card, live lyrics, and audio beat visualizers."),
            Section::Clock => t!("Idle clock display, date format, and weather on the pill."),
            Section::Battery => t!("Bluetooth accessory battery popups and low-battery alerts."),
            Section::Clipboard => t!("Clipboard history tracking and quick-paste shortcut."),
            Section::Sharing => t!("Local Wi-Fi file transfers with nearby PCs and phones."),
            Section::Capture => t!("Screenshots with annotation and screen recording options."),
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
    config::apply_component_theme(cx);
    crate::nearby::apply(cx);
    cx.refresh_windows();
    // Rapid theme changes must reach disk in the same order as the clicks.
    static WRITER: std::sync::OnceLock<std::sync::mpsc::Sender<StandaloneSettings>> = std::sync::OnceLock::new();
    let writer = WRITER.get_or_init(|| {
        let (send, receive) = std::sync::mpsc::channel::<StandaloneSettings>();
        std::thread::spawn(move || {
            while let Ok(first) = receive.recv() {
                let latest = receive.try_iter().last().unwrap_or(first);
                if let Err(e) = latest.save() {
                    log::warn!("islet-next: cannot save settings: {e}");
                    continue;
                }
                let _ = rf_win::single_instance::send_to(rf_islet::pipe::STANDALONE_APP, "reload");
            }
        });
        send
    });
    let _ = writer.send(to_save);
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
            .update(cx, |view, window, cx| {
                window.activate_window();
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

    let (w, h) = (px(880.), px(640.));
    let bounds = match cx.primary_display().map(|d| d.bounds()) {
        Some(d) => Bounds::new(point(d.origin.x + (d.size.width - w) / 2., d.origin.y + (d.size.height - h) / 2.), size(w, h)),
        None => Bounds::new(point(px(120.), px(100.)), size(w, h)),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(680.), px(480.))),
        window_background: theme::cleartype_material(WindowBackgroundAppearance::MicaBackdrop),
        focus: true,
        show: true,
        ..TitleBar::window_options()
    };
    match rf_islet::ui::open_root_window_now(opts, cx, move |_, cx| cx.new(|_| SettingsWin { section, last_dark: None })) {
        Ok((handle, _)) => {
            cx.set_global(SettingsWindowHandle(Some(handle)));
            rf_islet::ui::raise(handle, cx);
        }
        Err(e) => log::warn!("islet-next: cannot open settings window: {e:#}"),
    }
}

struct SettingsWin {
    section: Section,
    last_dark: Option<bool>,
}

fn card_fill(p: &WindowPalette) -> Hsla {
    p.card_bg
}

fn tray_fill(p: &WindowPalette) -> Hsla {
    if p.dark { hsla(0., 0., 0., 0.25) } else { hsla(0., 0., 0., 0.05) }
}

fn switch_control(id: impl Into<ElementId>, p: &WindowPalette, on: bool, set: impl Fn(&mut StandaloneSettings, bool) + 'static) -> AnyElement {
    let knob = if on { p.accent_text } else { p.text_secondary };
    let track = h_flex()
        .id(id)
        .w(px(38.))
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
        .gap_2p5()
        .items_center()
        .child(div().text_xs().text_color(p.text_secondary).child(if on { t!("On") } else { t!("Off") }))
        .child(track)
        .into_any_element()
}

fn action_button(id: impl Into<ElementId>, p: &WindowPalette, label: impl Into<SharedString>, on_click: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    div()
        .id(id)
        .h(px(30.))
        .px_3()
        .flex()
        .items_center()
        .rounded(RADIUS_SM)
        .bg(p.hover)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .text_color(p.text)
        .cursor_pointer()
        .hover(|s| s.bg(p.pressed))
        .child(label.into())
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

fn segmented_control<T: Copy + PartialEq + 'static>(
    id_prefix: &'static str,
    p: &WindowPalette,
    current: T,
    options: Vec<(T, String)>,
    set: fn(&mut StandaloneSettings, T),
) -> AnyElement {
    let mut tray = h_flex()
        .flex_wrap()
        .p(px(3.))
        .gap(px(2.))
        .rounded(RADIUS)
        .bg(tray_fill(p))
        .border_1()
        .border_color(p.border);
    for (i, (val, label)) in options.into_iter().enumerate() {
        let active = val == current;
        tray = tray.child(
            div()
                .id((id_prefix, i))
                .h(px(26.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(RADIUS_SM)
                .text_xs()
                .cursor_pointer()
                .when(active, |d| d.bg(p.accent).text_color(p.accent_text).font_weight(FontWeight::MEDIUM))
                .when(!active, |d| d.text_color(p.text_secondary).hover(|s| s.bg(p.hover).text_color(p.text)))
                .child(label)
                .on_click(move |_, _, cx| {
                    mutate_settings(cx, |s| set(s, val));
                }),
        );
    }
    tray.into_any_element()
}

fn card(p: &WindowPalette, icon: L, title: &'static str, desc: Option<String>, control: AnyElement) -> AnyElement {
    v_flex()
        .w_full()
        .rounded(RADIUS)
        .bg(card_fill(p))
        .border_1()
        .border_color(p.border)
        .child(
            h_flex()
                .min_h(px(62.))
                .px_4()
                .py_3()
                .gap_x_4()
                .gap_y_2()
                .items_center()
                .flex_wrap()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w(px(200.))
                        .gap_3()
                        .items_center()
                        .child(
                            div()
                                .size(px(32.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .flex_shrink_0()
                                .rounded(RADIUS_SM)
                                .bg(p.hover)
                                .child(Icon::new(icon).size(px(16.)).text_color(p.text)),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.text).child(title))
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

struct ThemeImportError(String);
impl Global for ThemeImportError {}

fn import_theme(_: &mut Window, cx: &mut App) {
    let (send, receive) = futures::channel::oneshot::channel();
    rf_win::sta::run(move |owner| {
        let Some(path) = rf_win::dialogs::pick(owner, t!("Import theme"), rf_win::dialogs::Pick::File { filters: &[("theme.toml", "*.toml")] }) else { return };
        let load = || -> Result<String, String> {
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let text = rf_islet::theme_file::toml_text(&bytes).ok_or_else(|| t!("Invalid theme file").to_string())?;
            let (dark, light) = rf_islet::theme_file::parse_colors(&text)?;
            if dark.is_empty() && light.is_empty() { return Err(t!("Invalid theme file").to_string()); }
            Ok(text)
        };
        let _ = send.send(load());
    });
    cx.spawn(async move |cx| {
        match receive.await {
            Ok(Ok(text)) => cx.update(|cx| {
                cx.set_global(ThemeImportError(String::new()));
                mutate_settings(cx, |s| s.theme_file = text);
            }),
            Ok(Err(err)) => cx.update(|cx| {
                cx.set_global(ThemeImportError(err));
                cx.refresh_windows();
            }),
            Err(_) => {}
        }
    }).detach();
}

fn capture_key(id: &'static str, p: &WindowPalette, s: &StandaloneSettings, recording: bool) -> AnyElement {
    let (title, key, other) = if recording {
        (t!("Screen recording shortcut"), &s.islet.recording_hotkey, &s.islet.screenshot_hotkey)
    } else {
        (t!("Screenshot shortcut"), &s.islet.screenshot_hotkey, &s.islet.recording_hotkey)
    };
    let label = if key.is_empty() { t!("Set shortcut").to_owned() } else { key.clone() };
    let (key, other) = (key.clone(), other.clone());
    action_button(id, p, label, move |window, cx| {
        rf_islet::ui::prompt::capture_shortcut(title, key.clone(), other.clone(), Box::new(move |key, cx| {
            mutate_settings(cx, |s| {
                if recording {
                    s.islet.recording_hotkey = key;
                } else {
                    s.islet.screenshot_hotkey = key;
                }
            });
        }), window, cx);
    })
}

fn edit_weather_city(current: String, window: &mut Window, cx: &mut App) {
    rf_islet::ui::prompt::ask_text(
        t!("City"),
        Some(t!("Enter a city name for weather forecasts (leave empty to clear).").to_string()),
        current,
        "Ha Noi".into(),
        t!("Save"),
        Box::new(|city, _, cx| {
            let clean = city.trim().to_string();
            mutate_settings(cx, move |s| {
                s.weather_location = clean.is_empty();
                s.weather_city = clean;
            });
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
        let mut col = v_flex()
            .w(px(228.))
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .px_2()
            .py_2()
            .gap_1();
        for (i, sec) in Section::ALL.into_iter().enumerate() {
            let active = self.section == sec;
            col = col.child(
                h_flex()
                    .id(("settings-nav", i))
                    .relative()
                    .w_full()
                    .h(px(36.))
                    .px_3()
                    .gap_2p5()
                    .items_center()
                    .rounded(RADIUS_SM)
                    .overflow_hidden()
                    .cursor_pointer()
                    .text_sm()
                    .when(active, |d| {
                        d.bg(p.selection)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(div().absolute().left_0().w(px(3.)).h(px(16.)).rounded_full().bg(p.accent))
                    })
                    .when(!active, |d| d.text_color(p.text_secondary).hover(|s| s.bg(p.hover).text_color(p.text)))
                    .child(Icon::new(sec.icon()).size(px(16.)).flex_shrink_0().when(active, |d| d.text_color(p.accent)))
                    .child(div().flex_1().min_w_0().truncate().whitespace_nowrap().child(sec.nav_label()))
                    .on_click(cx.listener(move |me, _, _, cx| {
                        me.section = sec;
                        cx.notify();
                    })),
            );
        }
        col
    }

    fn content(&self, p: &WindowPalette, s: &StandaloneSettings, cx: &App) -> Vec<AnyElement> {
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
                        action_button("gen-city", p, city_label, move |w, cx| edit_weather_city(city_now.clone(), w, cx)),
                    ),
                    card(
                        p,
                        L::MapPin,
                        t!("Use this PC's location"),
                        Some(t!("Windows Location Service (overrides the typed city when on).").into()),
                        switch_control("gen-loc", p, s.weather_location, |s, v| s.weather_location = v),
                    ),
                    card(
                        p,
                        L::Palette,
                        t!("Theme"),
                        None,
                        segmented_control(
                            "gen-theme",
                            p,
                            s.theme,
                            vec![
                                (ThemeMode::System, t!("System").into()),
                                (ThemeMode::Light, t!("Light theme").into()),
                                (ThemeMode::Dark, t!("Dark theme").into()),
                                (ThemeMode::Black, t!("Black (OLED)").into()),
                            ],
                            |s, v| s.theme = v,
                        ),
                    ),
                    card(
                        p, L::Palette, t!("Window material"), None,
                        segmented_control("window-material", p, s.window_material(), vec![
                            (Material::Mica, "Mica".into()),
                            (Material::MicaAlt, "Mica Alt".into()),
                            (Material::Acrylic, "Acrylic".into()),
                            (Material::Glass, "HyperGlass".into()),
                            (Material::Solid, t!("Solid background").into()),
                        ], |s, v| s.material = Some(v)),
                    ),
                    card(
                        p, L::Palette, t!("Custom theme"), Some(cx.try_global::<ThemeImportError>().filter(|e| !e.0.is_empty()).map(|e| e.0.clone()).unwrap_or_else(|| t!("Import the light and dark colors from a Rustyfiles theme.toml file.").into())),
                        h_flex().gap_1()
                            .child(action_button("theme-import", p, t!("Import theme"), import_theme))
                            .when(!s.theme_file.is_empty(), |d| d.child(action_button("theme-reset", p, t!("Reset theme"), |_, cx| {
                                mutate_settings(cx, |s| s.theme_file.clear());
                            }))).into_any_element(),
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
                        segmented_control(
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
                card(p, L::Volume2, t!("Quick alerts"), Some(t!("Islet takes the volume keys; an app that handles them itself stops receiving them. When the island is hidden, the keys go back to Windows.").into()),
                    switch_control("flash_volume", p, s.islet.flash_volume, |s, v| s.islet.flash_volume = v)),
                card(p, L::Sun, t!("Brightness"), Some(t!("Show changes to the laptop display brightness.").into()),
                    switch_control("flash_brightness", p, s.islet.flash_brightness, |s, v| s.islet.flash_brightness = v)),
                card(p, L::Bluetooth, t!("Battery alerts"), Some(t!("Show charger changes and the battery of newly connected devices.").into()),
                    switch_control("flash_battery", p, s.islet.flash_battery, |s, v| s.islet.flash_battery = v)),
                card(p, L::Maximize2, t!("Scroll on the island"), Some(t!("Scroll to change volume. Hold Ctrl and scroll to change brightness.").into()),
                    switch_control("scroll_adjust", p, s.islet.scroll_adjust, |s, v| s.islet.scroll_adjust = v)),
                card(
                    p,
                    L::Maximize2,
                    t!("Island size"),
                    Some(t!("80-115% in 5% steps. Double-click the slider to reset to 85%.").into()),
                    rf_islet::scale_slider::slider("islet-scale", s.islet.scale, p.accent, p.border, |v, cx| {
                        if cx.global::<StandaloneSettings>().islet.scale != v {
                            mutate_settings(cx, |s| s.islet.scale = v);
                        }
                    }),
                ),
                card(
                    p,
                    L::Monitor,
                    t!("Screen"),
                    Some(t!("Which monitor the island stands on.").into()),
                    segmented_control(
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
                    segmented_control(
                        "islet-speed",
                        p,
                        s.islet.speed,
                        SPEEDS.iter().map(|&v| (v, format!("{}.{}×", v / 10, v % 10))).collect(),
                        |s, v| s.islet.speed = v,
                    ),
                ),
                card(
                    p,
                    L::Sun,
                    if rf_islet::i18n::use_vi() { "Giao diện đảo" } else { "Island theme" },
                    None,
                    segmented_control("islet-theme", p, s.islet.surface_theme(),
                        rf_islet::settings::SurfaceTheme::choices(rf_islet::i18n::use_vi(), true),
                        |s, v| s.islet.theme = Some(v)),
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
                let mut apps_row = h_flex().flex_wrap().gap_1p5().justify_end().max_w(px(360.));
                for (i, path) in s.islet.home_apps.iter().enumerate() {
                    let name = std::path::Path::new(path).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
                    let gone = path.clone();
                    apps_row = apps_row.child(action_button(("home-app-rm", i), p, format!("{name}  ×"), move |_, cx| {
                        let gone = gone.clone();
                        mutate_settings(cx, move |s| s.islet.home_apps.retain(|a| *a != gone));
                    }));
                }
                if s.islet.home_apps.len() < HOME_APPS {
                    apps_row = apps_row.child(action_button("home-app-add", p, t!("Add…"), add_app));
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
                    segmented_control(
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
                card(p, L::Clock, t!("Idle layout"), Some(t!("Separate the battery or both weather and battery when available. Enable them below.").into()),
                    segmented_control("islet-idle-layout", p, s.islet.idle_layout, IdleLayout::choices(), |s, v| s.islet.idle_layout = v)),
                card(p, L::Clock, t!("Idle island"), Some(t!("Choose what to show and use the arrows to change the order.").into()), idle_controls("idle", p, s)),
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
                        action_button("share-name", p, dev_name, move |w, cx| edit_device_name(cur_name.clone(), w, cx)),
                    ),
                ]
            }
            Section::Capture => vec![
                card(p, L::Crop, t!("Screenshot shortcut"), Some(t!("Open the screenshot picker from any app.").into()), capture_key("cap-shot-key", p, s, false)),
                card(p, L::Video, t!("Screen recording shortcut"), Some(t!("Start or stop screen recording from any app.").into()), capture_key("cap-rec-key", p, s, true)),
                card(
                    p,
                    L::Crop,
                    t!("Screenshot"),
                    Some(t!("Annotate with a pen, arrows, rectangles, a highlighter or text. Everything stays on this PC.").into()),
                    switch_control("cap-shot", p, s.islet.screenshot, |s, v| s.islet.screenshot = v),
                ),
                card(p, L::Pen,
                    if rf_islet::i18n::use_vi() { "Chỉnh sửa trước khi sao chép" } else { t!("Edit before copying") },
                    Some((if rf_islet::i18n::use_vi() { "Vẽ hoặc khảm điểm ảnh rồi nhấn Enter hoặc Ctrl+C. Nhấn Esc để hủy." } else { t!("Draw or pixelate, then press Enter or Ctrl+C. Esc cancels.") }).into()),
                    switch_control("cap-shot-edit_first", p, s.islet.screenshot_edit_first, |s, v| s.islet.screenshot_edit_first = v)),
                card(p, L::Save,
                    if rf_islet::i18n::use_vi() { "Tự động lưu ảnh chụp" } else { t!("Save screenshots automatically") },
                    Some((if rf_islet::i18n::use_vi() { "Lưu vào Pictures › Screenshots. Tắt để tự lưu từng ảnh từ thẻ trên đảo." } else { t!("Save to Pictures › Screenshots. Turn off to save manually from the island.") }).into()),
                    switch_control("cap-shot-autosave", p, s.islet.screenshot_autosave, |s, v| s.islet.screenshot_autosave = v)),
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
                    segmented_control(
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
                    segmented_control(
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
        config::apply_window_material(window, cx);
        let p = WindowPalette::for_window(window);
        if self.last_dark != Some(p.dark) {
            self.last_dark = Some(p.dark);
            let h = rf_islet::ui::hwnd_of(window);
            if h != 0 {
                rf_win::window::set_dark_mode(h, p.dark);
            }
        }
        window.set_window_title(t!("Islet settings"));
        let s = cx.try_global::<StandaloneSettings>().cloned().unwrap_or_else(StandaloneSettings::load);
        v_flex()
            .size_full()
            .bg(p.window_bg)
            .text_color(p.text)
            .child(
                TitleBar::new()
                    .h(theme::TITLEBAR_H)
                    .bg(p.titlebar_bg)
                    .border_color(gpui_kit::transparent_black())
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(Icon::new(L::PanelTop).size(px(14.)).text_color(p.accent))
                            .child(div().font_weight(FontWeight::MEDIUM).text_color(p.text).child("Islet Next"))
                            .child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded_full()
                                    .bg(p.hover)
                                    .text_size(px(10.5))
                                    .text_color(p.text_tertiary)
                                    .child(format!("v{}", rf_islet::VERSION)),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.sidebar(&p, cx))
                    .child(
                        div()
                            .id("settings-scroll")
                            .flex_1()
                            .h_full()
                            .min_w_0()
                            .bg(p.content_bg)
                            .rounded_tl(px(8.))
                            .border_t_1()
                            .border_l_1()
                            .border_color(p.border)
                            .overflow_y_scroll()
                            .child(
                                v_flex()
                                    .w_full()
                                    .max_w(px(740.))
                                    .mx_auto()
                                    .px(px(28.))
                                    .py(px(24.))
                                    .gap(px(10.))
                                    .child(
                                        v_flex()
                                            .pb_2()
                                            .gap_1()
                                            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(self.section.nav_label()))
                                            .child(div().text_xs().text_color(p.text_secondary).child(self.section.subtitle())),
                                    )
                                    .children(self.content(&p, &s, cx)),
                            ),
                    ),
            )
    }
}

fn idle_controls(_id: &'static str, p: &WindowPalette, s: &StandaloneSettings) -> AnyElement {
    use rf_islet::{rest, ui::prompt};
    use self::action_button as button;
    let mut rows = div().flex().flex_col().gap_2();
    for (index, entry) in s.islet.rest_list().iter().enumerate() {
        let Some(item) = rest::RestItem::from_id(&entry.id) else { continue };
        let change = move |s: &mut StandaloneSettings, delta| {
            let list = s.islet.rest_list();
            s.islet.rest_items = Some(if delta == 0 { rest::toggled(&list, item.id()) } else { rest::moved(&list, item.id(), delta) });
        };
        rows = rows.child(div().flex().gap_2().items_center()
            .child(div().flex_1().text_sm().child(item.title()))
            .child(switch_control(("idle-on", index), p, entry.on, move |s, _| change(s, 0)))
            .child(button(("idle-up", index), p, "↑", move |_, cx| mutate_settings(cx, |s| change(s, -1))))
            .child(button(("idle-down", index), p, "↓", move |_, cx| mutate_settings(cx, |s| change(s, 1)))));
    }
    let text = s.islet.rest_text.clone();
    let name = s.islet.countdown_name.clone();
    let date = s.islet.countdown_date.clone();
    rows.child(div().flex().gap_2()
        .child(button("edit-idle", p, t!("Edit custom text"), move |window, cx| {
            prompt::edit_idle_text(text.clone(), window, cx, |value, cx| mutate_settings(cx, |s| s.islet.rest_text = value));
        }))
        .child(button("clear-idle", p, t!("Clear"), |_, cx| mutate_settings(cx, |s| s.islet.rest_text.clear()))))
        .child(div().flex().gap_2()
            .child(button("edit-count", p, t!("Set countdown"), move |window, cx| {
                prompt::edit_countdown(name.clone(), date.clone(), window, cx, |name, date, cx| mutate_settings(cx, |s| {
                    s.islet.countdown_name = name;
                    s.islet.countdown_date = date;
                }));
            }))
            .child(button("clear-count", p, t!("Clear"), |_, cx| mutate_settings(cx, |s| {
                s.islet.countdown_name.clear();
                s.islet.countdown_date.clear();
            }))))
        .into_any_element()
}
