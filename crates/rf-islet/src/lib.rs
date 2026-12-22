//! Islet shared crate: the dynamic island's logic, settings, UI, and host abstraction shared between Rustyfiles + Islet and
//! standalone Islet Next.

pub const VERSION: &str = "0.14.2";

pub mod acts;
pub mod bubble;
pub mod clips;
pub mod clock;
pub mod downloads;
pub mod flash;
pub mod folders;
pub mod glass;
pub mod host;
pub mod i18n;
pub mod island;
pub mod links;
pub mod lunar;
pub mod lyrics;
pub mod note_window;
pub mod notes;
pub mod phone;
pub mod picker;
pub mod pipe;
pub mod rest;
pub mod room;
pub mod scale_slider;
pub mod settings;
pub mod shape;
pub mod share;
pub mod shot_window;
pub mod screenshot;
pub mod storage;
pub mod tools_window;
pub mod theme_file;
pub mod ui;
mod views;
