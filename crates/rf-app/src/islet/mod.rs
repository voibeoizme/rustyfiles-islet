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
pub(crate) const VERSION: &str = "0.9.0";

pub(crate) mod acts;
pub(crate) mod room;
mod bubble;
mod note_window;
pub(crate) mod clips;
pub(crate) mod clock;
pub(crate) mod downloads;
pub(crate) mod control;
pub(crate) mod island;
pub(crate) mod links;
pub(crate) mod folders;
pub(crate) mod lyrics;
pub(crate) mod notes;
pub(crate) mod page;
pub(crate) mod phone;
mod picker;
mod shot_window;
pub(crate) mod shape;
pub(crate) mod share;
mod views;
pub(crate) mod settings;
