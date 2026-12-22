//! Shared GPUI window/UI helpers for Islet windows (`hwnd_of`, `raise`, `icons`, `weather_code_label`, `theme`, `prompt`).

use std::path::PathBuf;
use std::sync::RwLock;

use gpui_kit::*;

static REVEAL_FILE: RwLock<Option<fn(PathBuf)>> = RwLock::new(None);

/// Registers the host callback that shows a file in its parent folder (e.g. Rustyfiles or Explorer).
pub fn set_reveal_file(f: fn(PathBuf)) {
    if let Ok(mut slot) = REVEAL_FILE.write() {
        *slot = Some(f);
    }
}

/// Reveals `path` in the file manager (using the host handler, or `explorer.exe /select` when standalone).
pub fn reveal_file(path: PathBuf) {
    if let Ok(slot) = REVEAL_FILE.read()
        && let Some(f) = *slot
    {
        f(path);
        return;
    }
    std::thread::spawn(move || {
        let p = path.display().to_string();
        rf_win::look::win::allow_any_foreground();
        let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{p}")).spawn();
    });
}

/// Returns the native Win32 HWND for a GPUI window, or 0 if unavailable.
pub fn hwnd_of(window: &Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

/// Brings a window just opened from the island to the front of every app, with the keyboard. The island never takes the foreground,
/// so Windows' foreground lock would often leave the new window under the app in use: on top of all for a second (it shows above
/// whatever is in front), the foreground taken the sure way, then an ordinary window again.
pub fn raise(handle: AnyWindowHandle, cx: &mut App) {
    let Ok(hwnd) = handle.update(cx, |_, window, _| hwnd_of(window)) else {
        return;
    };
    if hwnd == 0 {
        return;
    }
    rf_win::look::win::allow_any_foreground();
    let _ = rf_win::window::set_topmost(hwnd, true);
    rf_win::window::bring_to_front(hwnd);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(1000)).await;
        let _ = rf_win::window::set_topmost(hwnd, false);
    })
    .detach();
}

pub mod icons {
    use std::sync::Arc;

    use gpui_kit::RenderImage;
    use rf_win::dock::IconSource;

    pub fn load_bgra(srcs: &[IconSource], px: u32) -> Option<rf_win::thumbs::Bgra> {
        match rf_win::dock::iconload::load_one(srcs, px) {
            Ok(bgra) => Some(bgra),
            Err(e) => {
                log::debug!("islet icon {:?}: {e:#}", srcs.first());
                None
            }
        }
    }

    pub fn to_image(bgra: rf_win::thumbs::Bgra) -> Option<Arc<RenderImage>> {
        let buf = image::RgbaImage::from_raw(bgra.width, bgra.height, bgra.data)?;
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(buf)])))
    }
}

/// Weather condition label for a WMO weather code (`rf_win::weather::Condition`), localized via `t!`.
pub fn weather_code_label(code: u8) -> Option<&'static str> {
    use rf_win::weather::{Condition, condition};
    use crate::t;
    Some(match condition(code) {
        Condition::Clear => t!("Clear sky"),
        Condition::MainlyClear => t!("Mainly clear"),
        Condition::PartlyCloudy => t!("Partly cloudy"),
        Condition::Overcast => t!("Overcast"),
        Condition::Fog => t!("Fog"),
        Condition::Drizzle => t!("Drizzle"),
        Condition::Rain => t!("Rain"),
        Condition::FreezingRain => t!("Freezing rain"),
        Condition::RainShowers => t!("Rain showers"),
        Condition::Snow => t!("Snow"),
        Condition::SnowGrains => t!("Snow grains"),
        Condition::SnowShowers => t!("Snow showers"),
        Condition::Thunderstorm => t!("Thunderstorm"),
        Condition::ThunderstormHail => t!("Thunderstorm with hail"),
        Condition::Unknown => return None,
    })
}

pub mod theme {
    use std::sync::RwLock;

    use gpui_kit::*;

    pub const RADIUS: Pixels = px(8.);
    pub const RADIUS_SM: Pixels = px(6.);
    pub const TITLEBAR_H: Pixels = px(40.);

    #[derive(Clone, Copy)]
    pub struct WindowPalette {
        pub dark: bool,
        pub window_bg: Hsla,
        pub titlebar_bg: Hsla,
        pub content_bg: Hsla,
        pub card_bg: Hsla,
        pub border: Hsla,
        pub divider: Hsla,
        pub text: Hsla,
        pub text_secondary: Hsla,
        pub text_tertiary: Hsla,
        pub accent: Hsla,
        pub accent_text: Hsla,
        pub hover: Hsla,
        pub pressed: Hsla,
        pub selection: Hsla,
        pub danger: Hsla,
    }

    fn hex(c: u32) -> Hsla {
        rgb(c).into()
    }

    fn hexa(c: u32, a: f32) -> Hsla {
        let mut h: Hsla = rgb(c).into();
        h.a = a;
        h
    }

    impl WindowPalette {
        pub fn light() -> Self {
            let accent = rf_win::accent::system_palette().map(|a| a.dark1()).unwrap_or(0x005FB8);
            Self {
                dark: false,
                window_bg: hexa(0xF3F3F3, 0.30),
                titlebar_bg: hexa(0xEBEBEB, 0.0),
                content_bg: hexa(0xFFFFFF, 0.50),
                card_bg: hex(0xF9F9F9),
                border: hexa(0x000000, 0.07),
                divider: hexa(0x000000, 0.07),
                text: hexa(0x000000, 0.90),
                text_secondary: hexa(0x000000, 0.62),
                text_tertiary: hexa(0x000000, 0.45),
                accent: hex(accent),
                accent_text: hex(0xFFFFFF),
                hover: hexa(0x000000, 0.04),
                pressed: hexa(0x000000, 0.07),
                selection: hexa(0x000000, 0.06),
                danger: hex(0xC42B1C),
            }
        }

        pub fn dark() -> Self {
            let accent = rf_win::accent::system_palette().map(|a| a.light2()).unwrap_or(0x60CDFF);
            Self {
                dark: true,
                window_bg: hexa(0x202020, 0.40),
                titlebar_bg: hexa(0x1C1C1C, 0.0),
                content_bg: hexa(0x141414, 0.45),
                card_bg: hex(0x2C2C2C),
                border: hexa(0xFFFFFF, 0.08),
                divider: hexa(0xFFFFFF, 0.07),
                text: hexa(0xFFFFFF, 0.94),
                text_secondary: hexa(0xFFFFFF, 0.70),
                text_tertiary: hexa(0xFFFFFF, 0.46),
                accent: hex(accent),
                accent_text: hexa(0x000000, 0.90),
                hover: hexa(0xFFFFFF, 0.06),
                pressed: hexa(0xFFFFFF, 0.10),
                selection: hexa(0xFFFFFF, 0.085),
                danger: hex(0xFF99A4),
            }
        }

        pub fn for_window(window: &Window) -> Self {
            if let Ok(slot) = PALETTE_PROVIDER.read()
                && let Some(f) = *slot
            {
                return f(window);
            }
            match window.appearance() {
                WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
                _ => Self::light(),
            }
        }
    }

    type WindowStyleFn = fn(&mut Window, &mut App);
    static WINDOW_STYLE: std::sync::OnceLock<WindowStyleFn> = std::sync::OnceLock::new();

    pub fn set_window_style(f: WindowStyleFn) {
        let _ = WINDOW_STYLE.set(f);
    }

    pub fn apply_window_style(window: &mut Window, cx: &mut App) {
        if let Some(f) = WINDOW_STYLE.get() { f(window, cx); }
    }

    type PaletteFn = fn(&Window) -> WindowPalette;
    type MaterialFn = fn(WindowBackgroundAppearance) -> WindowBackgroundAppearance;

    static PALETTE_PROVIDER: RwLock<Option<PaletteFn>> = RwLock::new(None);
    static MATERIAL_PROVIDER: RwLock<Option<MaterialFn>> = RwLock::new(None);

    pub fn set_palette_provider(f: PaletteFn) {
        if let Ok(mut slot) = PALETTE_PROVIDER.write() {
            *slot = Some(f);
        }
    }

    pub fn set_material_provider(f: MaterialFn) {
        if let Ok(mut slot) = MATERIAL_PROVIDER.write() {
            *slot = Some(f);
        }
    }

    pub fn cleartype_material(wanted: WindowBackgroundAppearance) -> WindowBackgroundAppearance {
        if let Ok(slot) = MATERIAL_PROVIDER.read()
            && let Some(f) = *slot
        {
            return f(wanted);
        }
        match wanted {
            WindowBackgroundAppearance::Transparent | WindowBackgroundAppearance::Opaque => wanted,
            _ if std::env::var_os("RUSTYFILES_NO_BACKDROP").is_none() && rf_win::osver::system_backdrops() => wanted,
            _ => WindowBackgroundAppearance::Opaque,
        }
    }
}

pub mod prompt {
    use std::sync::RwLock;

    use gpui_kit::component::{h_flex, v_flex};
    use gpui_kit::prelude::FluentBuilder as _;
    use gpui_kit::*;

    pub type PromptCallback = Box<dyn FnOnce(String, &mut Window, &mut App)>;
    pub type PromptHandler = fn(
        title: &'static str,
        detail: Option<String>,
        initial: String,
        placeholder: String,
        ok_label: &'static str,
        on_ok: PromptCallback,
        window: &mut Window,
        cx: &mut App,
    );

    static HANDLER: RwLock<Option<PromptHandler>> = RwLock::new(None);

    pub fn set_text_prompt(f: PromptHandler) {
        if let Ok(mut slot) = HANDLER.write() {
            *slot = Some(f);
        }
    }

    pub fn ask_text(
        title: &'static str,
        detail: Option<String>,
        initial: String,
        placeholder: String,
        ok_label: &'static str,
        on_ok: PromptCallback,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Ok(slot) = HANDLER.read()
            && let Some(f) = *slot
        {
            f(title, detail, initial, placeholder, ok_label, on_ok, window, cx);
            return;
        }
        show_builtin(title, detail, initial, placeholder, ok_label, PromptAction::Text(on_ok), window, cx);
    }

    pub fn edit_idle_text(current: String, window: &mut Window, cx: &mut App, save: fn(String, &mut App)) {
        ask_text(crate::t!("Custom text"), Some(crate::t!("One line, up to 40 characters.").into()), current, String::new(),
            crate::t!("Save"), Box::new(move |value, _, cx| save(crate::rest::clip_text(&value), cx)), window, cx);
    }

    pub fn edit_countdown(name: String, date: String, window: &mut Window, cx: &mut App, save: fn(String, String, &mut App)) {
        // The host closes its active prompt after the callback, including any
        // replacement prompt opened by that callback. Keep both fields together.
        show_builtin(crate::t!("Day countdown"), None, name, String::new(), crate::t!("Save"),
            PromptAction::Countdown { date, save }, window, cx);
    }

    type ShortcutSave = Box<dyn FnOnce(String, &mut App)>;

    /// The shortcut a key press stands for, as settings.toml stores it ("ctrl-alt-s").
    fn pressed_chord(k: &Keystroke) -> String {
        let m = &k.modifiers;
        let mut chord = String::new();
        for (held, name) in [(m.control, "ctrl-"), (m.alt, "alt-"), (m.shift, "shift-"), (m.platform, "win-")] {
            if held {
                chord.push_str(name);
            }
        }
        chord.push_str(&k.key);
        chord
    }

    /// "ctrl-alt-s" as it is shown: "Ctrl + Alt + S".
    fn shown_chord(chord: &str) -> String {
        let (mods, key) = match chord.strip_suffix("--") {
            Some(m) => (m, "-"),
            None => chord.rsplit_once('-').unwrap_or(("", chord)),
        };
        mods.split('-')
            .filter(|p| !p.is_empty())
            .chain([key])
            .map(|p| {
                let mut c = p.chars();
                c.next().map_or_else(String::new, |first| first.to_uppercase().chain(c).collect())
            })
            .collect::<Vec<_>>()
            .join(" + ")
    }

    /// The window a capture shortcut is recorded in: the combination is pressed, not typed.
    struct ShortcutRecorder {
        title: &'static str,
        chord: String,
        other: String,
        refused: bool,
        focus: FocusHandle,
        save: Option<ShortcutSave>,
        _keys: Subscription,
    }

    impl ShortcutRecorder {
        fn pressed(&mut self, k: &Keystroke, window: &mut Window, cx: &mut Context<Self>) {
            let m = &k.modifiers;
            let bare = !m.control && !m.alt && !m.shift && !m.platform;
            match k.key.as_str() {
                "escape" if bare => return window.remove_window(),
                "enter" if bare => return self.submit(window, cx),
                "backspace" | "delete" if bare => {
                    self.chord.clear();
                    self.refused = false;
                }
                _ => match crate::settings::capture_hotkey(&pressed_chord(k), &self.other) {
                    Some(chord) => {
                        self.chord = chord;
                        self.refused = false;
                    }
                    None => self.refused = true,
                },
            }
            cx.notify();
        }

        fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            if let Some(save) = self.save.take() {
                window.remove_window();
                save(std::mem::take(&mut self.chord), cx);
            }
        }
    }

    impl Render for ShortcutRecorder {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            super::theme::apply_window_style(window, cx);
            let p = super::theme::WindowPalette::for_window(window);
            let (shown, color) = if self.chord.is_empty() {
                (crate::t!("Press the keys…").to_string(), p.text_tertiary)
            } else {
                (shown_chord(&self.chord), p.text)
            };
            let (note, note_color) = if self.refused {
                (crate::t!("That combination cannot be used. Hold Ctrl, Alt, Shift or Win with another key, different from the other capture shortcut."), p.danger)
            } else {
                (crate::t!("Press the key combination. Backspace turns the shortcut off."), p.text_secondary)
            };
            let button = |id: &'static str, label: &'static str| {
                div().id(id).px(px(12.)).py(px(6.)).rounded(super::theme::RADIUS_SM).cursor_pointer().text_xs().child(label)
            };
            v_flex()
                .track_focus(&self.focus)
                .size_full()
                .p(px(16.))
                .pt(px(36.))
                .gap(px(10.))
                .bg(p.card_bg)
                .text_color(p.text)
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(self.title))
                .child(div().text_xs().text_color(note_color).child(note))
                .child(
                    div()
                        .h(px(34.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .rounded(super::theme::RADIUS_SM)
                        .border_1()
                        .border_color(if self.refused { p.danger } else { p.accent })
                        .text_sm()
                        .text_color(color)
                        .child(shown),
                )
                .child(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap(px(8.))
                        .child(button("islet-keys-cancel", crate::t!("Cancel")).bg(p.hover).on_click(|_, window, _| window.remove_window()))
                        .child(
                            button("islet-keys-save", crate::t!("Save"))
                                .bg(p.accent)
                                .text_color(p.accent_text)
                                .on_click(cx.listener(|me, _, window, cx| me.submit(window, cx))),
                        ),
                )
        }
    }

    /// Records a capture shortcut in a small window over the settings window.
    pub fn capture_shortcut(
        title: &'static str, initial: String, other: String, save: ShortcutSave,
        parent: &mut Window, cx: &mut App,
    ) {
        let mut bounds = parent.bounds();
        bounds.origin.x += (bounds.size.width - px(360.)) / 2.;
        bounds.origin.y += (bounds.size.height - px(210.)) / 2.;
        bounds.size = size(px(360.), px(210.));
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some(title.into()), appears_transparent: true, ..Default::default() }),
            is_resizable: false,
            is_minimizable: false,
            window_background: super::theme::cleartype_material(WindowBackgroundAppearance::MicaBackdrop),
            ..Default::default()
        };
        let _ = super::open_root_window_now(opts, cx, move |window, cx| {
            let own = window.window_handle();
            let view = cx.new(|cx: &mut Context<ShortcutRecorder>| {
                let me = cx.weak_entity();
                // before the key bindings: a combination bound to an action must be recorded, not run
                let keys = cx.intercept_keystrokes(move |ev, window, cx| {
                    if window.window_handle() == own {
                        cx.stop_propagation();
                        let _ = me.update(cx, |me, cx| me.pressed(&ev.keystroke, window, cx));
                    }
                });
                ShortcutRecorder { title, chord: initial, other, refused: false, focus: cx.focus_handle(), save: Some(save), _keys: keys }
            });
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            view
        });
    }

    use gpui_kit::component::input::{Input, InputEvent, InputState};

    enum PromptAction<D> {
        Text(PromptCallback),
        Countdown { date: D, save: fn(String, String, &mut App) },
    }

    struct BuiltinPrompt {
        title: &'static str,
        detail: Option<String>,
        input: Entity<InputState>,
        ok_label: &'static str,
        action: Option<PromptAction<Entity<InputState>>>,
        invalid_date: bool,
        _events: Vec<Subscription>,
    }

    impl BuiltinPrompt {
        fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            let text = self.input.read(cx).value().to_string();
            if let Some(PromptAction::Countdown { date, save }) = &self.action {
                let value = date.read(cx).value();
                let Some((name, value)) = crate::rest::countdown_fields(&text, &value) else {
                    self.invalid_date = true;
                    date.update(cx, |s, cx| s.focus(window, cx));
                    cx.notify();
                    return;
                };
                save(name, value, cx);
                self.action = None;
                window.remove_window();
            } else if let Some(PromptAction::Text(cb)) = self.action.take() {
                window.remove_window();
                cb(text, window, cx);
            }
        }
    }

    impl Render for BuiltinPrompt {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            super::theme::apply_window_style(window, cx);
            let p = super::theme::WindowPalette::for_window(window);
            let date = match &self.action {
                Some(PromptAction::Countdown { date, .. }) => Some(date),
                _ => None,
            };
            v_flex()
                .size_full()
                .p(px(16.))
                .gap(px(12.))
                .bg(p.card_bg)
                .text_color(p.text)
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(self.title))
                .when_some(self.detail.clone(), |d, text| d.child(div().text_xs().text_color(p.text_secondary).child(text)))
                .when(date.is_some(), |d| d.child(div().text_xs().child(crate::t!("Event name"))))
                .child(Input::new(&self.input))
                .when_some(date, |d, date| d
                    .child(div().text_xs().child(format!("{} (YYYY-MM-DD)", crate::t!("Event date"))))
                    .child(Input::new(date))
                    .when(self.invalid_date, |d| d.child(div().text_xs().text_color(p.danger)
                        .child(crate::t!("Invalid date. Use YYYY-MM-DD.")))))

                .child(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("islet-prompt-cancel")
                                .px(px(12.))
                                .py(px(6.))
                                .rounded(super::theme::RADIUS_SM)
                                .bg(p.hover)
                                .cursor_pointer()
                                .text_xs()
                                .child(crate::t!("Cancel"))
                                .on_click(|_, window, _| window.remove_window()),
                        )
                        .child(
                            div()
                                .id("islet-prompt-ok")
                                .px(px(12.))
                                .py(px(6.))
                                .rounded(super::theme::RADIUS_SM)
                                .bg(p.accent)
                                .text_color(p.accent_text)
                                .cursor_pointer()
                                .text_xs()
                                .child(self.ok_label)
                                .on_click(cx.listener(|me, _, window, cx| me.submit(window, cx))),
                        ),
                )
        }
    }

    fn show_builtin(
        title: &'static str,
        detail: Option<String>,
        initial: String,
        placeholder: String,
        ok_label: &'static str,
        action: PromptAction<String>,
        parent: &mut Window,
        cx: &mut App,
    ) {
        let mut bounds = parent.bounds();
        let dialog = match &action {
            PromptAction::Text(_) => size(px(360.), px(170.)),
            PromptAction::Countdown { .. } => size(px(400.), px(320.)),
        };
        bounds.origin.x += (bounds.size.width - dialog.width) / 2.;
        bounds.origin.y += (bounds.size.height - dialog.height) / 2.;
        bounds.size = dialog;
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some(title.into()), appears_transparent: true, ..Default::default() }),
            is_resizable: false,
            is_minimizable: false,
            window_background: super::theme::cleartype_material(WindowBackgroundAppearance::MicaBackdrop),
            ..Default::default()
        };
        let _ = super::open_root_window_now(opts, cx, move |window, cx| {
            let input = cx.new(|cx| {
                let mut st = gpui_kit::component::input::InputState::new(window, cx).placeholder(placeholder);
                if !initial.is_empty() {
                    st.set_value(initial, window, cx);
                }
                st
            });
            cx.new(|cx: &mut Context<BuiltinPrompt>| {
                let mut events = Vec::new();
                let action = match action {
                    PromptAction::Text(cb) => PromptAction::Text(cb),
                    PromptAction::Countdown { date, save } => {
                        let date = cx.new(|cx| {
                            let mut st = InputState::new(window, cx).placeholder("YYYY-MM-DD");
                            st.set_value(date, window, cx);
                            st
                        });
                        let next = date.clone();
                        events.push(cx.subscribe_in(&input, window, move |_, _, ev: &InputEvent, window, cx| {
                            if let InputEvent::PressEnter { .. } = ev {
                                next.update(cx, |s, cx| s.focus(window, cx));
                            }
                        }));
                        events.push(cx.subscribe_in(&date, window, |me, _, ev: &InputEvent, window, cx| {
                            if let InputEvent::PressEnter { .. } = ev {
                                me.submit(window, cx);
                            } else if matches!(ev, InputEvent::Change) && me.invalid_date {
                                me.invalid_date = false;
                                cx.notify();
                            }
                        }));
                        input.update(cx, |s, cx| s.focus(window, cx));
                        PromptAction::Countdown { date, save }
                    }
                };
                BuiltinPrompt { title, detail, input, ok_label, action: Some(action), invalid_date: false, _events: events }
            })
        });
    }
}

/// `gpui_kit::open_window` the way it was before kit 1.0 (as rf-app's `look::window::open_root_window_now`): the window exists when
/// this returns. Kit 1.0 opens it through a task, and a task that is dropped never opens its window.
pub fn open_root_window_now<V: gpui_kit::Render>(
    options: gpui_kit::WindowOptions,
    cx: &mut gpui_kit::App,
    build: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::Entity<V> + 'static,
) -> anyhow::Result<(gpui_kit::AnyWindowHandle, gpui_kit::Entity<V>)> {
    use gpui_kit::AppContext as _;
    let built = std::rc::Rc::new(std::cell::RefCell::new(None));
    let window = cx.open_window_sync(options, {
        let built = built.clone();
        move |window, cx| {
            let view = build(window, cx);
            *built.borrow_mut() = Some(view.clone());
            cx.new(|cx| gpui_kit::base::Root::new(view, window, cx))
        }
    })?;
    let view = built.borrow_mut().take().expect("open_window_sync ran its build closure");
    Ok((window.into(), view))
}

#[cfg(test)]
mod tests {
    use super::weather_code_label;
    use crate::i18n::{Lang, set_lang};

    #[test]
    fn weather_labels_translate_cleanly() {
        set_lang(Lang::En);
        assert_eq!(weather_code_label(0), Some("Clear sky"));
        assert_eq!(weather_code_label(2), Some("Partly cloudy"));
        set_lang(Lang::Vi);
        assert_eq!(weather_code_label(2), Some("Có mây rải rác"));
    }
}
