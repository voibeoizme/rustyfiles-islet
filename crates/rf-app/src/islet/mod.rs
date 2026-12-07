//! Islet: the dynamic island brought over from the Islet app (C# WPF, personal use) into this personal build of rustyfiles.
//!
//! Everything of Islet lives under this folder (and `rf_win::islet` for the Windows calls), so the upstream files change as little as
//! possible: the Settings page list (`settings_view.rs`), one field of `Settings` (`islet`), the module line in `lib.rs`.
//!
//! STAGE 0 (0.1.0): the Settings › Islet page and the settings themselves, saved in `settings.toml` under `[islet]`.
//! STAGE 1 (0.2.0): the island itself, a process of its own (`rustyfiles.exe --islet`, `control.rs`) with one window at the top of the
//! screen and the Dock's glass (`island.rs`); its shape and motion are pure and tested (`shape.rs`).
//! STAGE 2 (0.3.0): the music: the song on the pill, the player (seek, -10 s / +10 s, the output device) and the big island with the
//! lyrics (`lyrics.rs`: LRCLIB, then NetEase); drawn in `views.rs`.
//! STAGE 3 (0.4.0): the clock card (timer, stopwatch: `clock.rs`), the weather on the pill, the batteries and the low-battery notice.
//! STAGE 4 (0.5.0): files over the local network with the Islet apps (Windows, Android): drop files on the island to send them, accept
//! or decline what comes in (`share.rs`; the protocol is the `rf-isletlan` crate).
//! STAGE 5 (0.6.0): the clipboard's history (`clips.rs`) and quick notes (`notes.rs`) as tabs of the clock card, "Copied" on the pill,
//! and quick paste (hold the middle button; `rf_win::quickpaste`).

/// The Islet part's own version (3 numbers; the 2nd and 3rd go up to 10, then carry: 0.1.10 -> 0.2.0).
pub(crate) use rf_islet::VERSION;

pub(crate) use rf_islet::{settings, tools_window};
pub(crate) mod control;
mod host;
pub(crate) mod page;

fn convert_palette(window: &gpui_kit::Window) -> rf_islet::ui::theme::WindowPalette {
    let p = crate::theme::Palette::for_window(window);
    rf_islet::ui::theme::WindowPalette {
        dark: p.dark,
        window_bg: p.window_bg,
        titlebar_bg: p.titlebar_bg,
        content_bg: p.content_bg,
        card_bg: p.card_bg,
        border: p.border,
        divider: p.divider,
        text: p.text,
        text_secondary: p.text_secondary,
        text_tertiary: p.text_tertiary,
        accent: p.accent,
        accent_text: p.accent_text,
        hover: p.hover,
        pressed: p.pressed,
        selection: p.selection,
        danger: p.danger,
    }
}

fn show_prompt(
    title: &'static str,
    detail: Option<String>,
    initial: String,
    placeholder: String,
    ok_label: &'static str,
    on_ok: rf_islet::ui::prompt::PromptCallback,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) {
    let cb = std::rc::Rc::new(std::cell::RefCell::new(Some(on_ok)));
    let ok = crate::prompt::Button::new(ok_label, crate::prompt::Kind::Primary, move |text, w, cx| {
        if let Some(f) = cb.borrow_mut().take() {
            f(text.unwrap_or_default(), w, cx);
        }
        Ok(())
    });
    crate::prompt::show(title, detail, Some((initial, placeholder)), vec![ok, crate::prompt::Button::cancel()], window, cx);
}

/// Registers Rustyfiles' storage, translations, window theme, prompt, reveal handler, and pipe name into `rf-islet`.
pub(crate) fn init_host() {
    rf_islet::storage::set_app_dir(crate::settings::app_dir);
    rf_islet::i18n::set_translator(crate::i18n::t);
    rf_islet::pipe::set_pipe_app(control::APP);
    rf_islet::ui::set_reveal_file(host::show_in_rustyfiles);
    rf_islet::ui::theme::set_palette_provider(convert_palette);
    rf_islet::ui::theme::set_material_provider(crate::theme::cleartype_material);
    rf_islet::ui::prompt::set_text_prompt(show_prompt);
}

/// Runs the island process hosted inside Rustyfiles.
pub(crate) fn run(messages: Option<futures::channel::mpsc::UnboundedReceiver<String>>, cx: &mut gpui_kit::App) {
    rf_islet::island::run(std::sync::Arc::new(host::RustyfilesHost::default()), messages, cx);
}
