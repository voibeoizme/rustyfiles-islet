//! Islet: the dynamic island brought over from the Islet app (C# WPF, personal use) into this personal build of rustyfiles.
//!
//! Everything of Islet lives under this folder (and `rf_win::islet` for the Windows calls), so the upstream files change as little as
//! possible: the Settings page list (`settings_view.rs`), one field of `Settings` (`islet`), the module line in `lib.rs`.
//!
//! STAGE 0 (this version): the Settings › Islet page and the settings themselves, saved in `settings.toml` under `[islet]`. The island
//! itself comes in stage 1; until then the page says so and nothing runs.

/// The Islet part's own version (3 numbers; the 2nd and 3rd go up to 10, then carry: 0.1.10 -> 0.2.0).
pub(crate) const VERSION: &str = "0.1.0";

pub(crate) mod page;
pub(crate) mod settings;
