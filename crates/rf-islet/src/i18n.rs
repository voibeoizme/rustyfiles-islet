//! Minimal localization for Islet: delegates to the host's translator when registered (so `rf-app` keeps all its languages), and
//! otherwise uses the embedded Vietnamese table (`crates/rf-app/locales/vi.json`) with English keys as fallback.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, RwLock};

type TranslatorFn = fn(&'static str) -> &'static str;

static TRANSLATOR: RwLock<Option<TranslatorFn>> = RwLock::new(None);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    System,
    Vi,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Lang {
        match code.trim().to_ascii_lowercase().as_str() {
            "vi" | "vi-vn" => Lang::Vi,
            "en" | "en-us" | "en-gb" => Lang::En,
            _ => Lang::System,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::System => "system",
            Lang::Vi => "vi",
            Lang::En => "en",
        }
    }
}

// 0 = System, 1 = Vi, 2 = En
static LANG: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    static TEST_LANG: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
}

/// Registers the host translator (used by `rf-app` to route `rf_islet` strings through its full locale table).
pub fn set_translator(f: TranslatorFn) {
    if let Ok(mut slot) = TRANSLATOR.write() {
        *slot = Some(f);
    }
}

/// Sets the standalone language (`System`, `Vi`, `En`).
pub fn set_lang(lang: Lang) {
    let code = match lang {
        Lang::System => 0,
        Lang::Vi => 1,
        Lang::En => 2,
    };
    #[cfg(test)]
    TEST_LANG.set(Some(code));
    #[cfg(not(test))]
    LANG.store(code, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    #[cfg(test)]
    let code = TEST_LANG.get().unwrap_or_else(|| LANG.load(Ordering::Relaxed));
    #[cfg(not(test))]
    let code = LANG.load(Ordering::Relaxed);
    match code {
        1 => Lang::Vi,
        2 => Lang::En,
        _ => Lang::System,
    }
}

pub fn use_vi() -> bool {
    match lang() {
        Lang::Vi => true,
        Lang::En => false,
        Lang::System => system_is_vi(),
    }
}

fn system_is_vi() -> bool {
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut buf = [0u16; 85];
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut buf), 0) };
    if n <= 1 {
        return false;
    }
    let tag = String::from_utf16_lossy(&buf[..n as usize - 1]).to_ascii_lowercase();
    tag == "vi" || tag.starts_with("vi-")
}

const VI_JSON: &str = include_str!("../../rf-app/locales/vi.json");

static VI_TABLE: LazyLock<HashMap<u32, &'static str>> = LazyLock::new(|| {
    let raw: HashMap<String, String> = serde_json::from_str(VI_JSON).unwrap_or_default();
    raw.into_iter()
        .filter_map(|(k, v)| Some((u32::from_str_radix(&k, 16).ok()?, &*Box::leak(v.into_boxed_str()))))
        .collect()
});

pub const fn fnv1a(s: &str) -> u32 {
    let bytes = s.as_bytes();
    let mut h: u32 = 0x811C_9DC5;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u32;
        h = h.wrapping_mul(0x0100_0193);
        i += 1;
    }
    h
}

/// Translates `key` via the host translator if registered, otherwise via the standalone Vietnamese/English lookup.
pub fn t(key: &'static str) -> &'static str {
    if let Ok(slot) = TRANSLATOR.read()
        && let Some(f) = *slot
    {
        return f(key);
    }
    if use_vi()
        && let Some(&vi) = VI_TABLE.get(&fnv1a(key))
    {
        return vi;
    }
    key
}

#[macro_export]
macro_rules! t {
    ($key:expr) => {
        $crate::i18n::t($key)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_lookup_translates_quick_paste_to_vietnamese_and_english() {
        set_lang(Lang::Vi);
        assert_eq!(t("Quick paste"), "Dán nhanh");
        set_lang(Lang::En);
        assert_eq!(t("Quick paste"), "Quick paste");
    }
}
