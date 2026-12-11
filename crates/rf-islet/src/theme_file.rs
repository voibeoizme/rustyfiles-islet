//! Rustyfiles theme.toml colour format, shared by both Windows hosts.
use gpui_kit::Hsla;

/// The palette's colours a theme may set, by their names in `theme.toml`.
pub const COLOR_KEYS: &[&str] = &[
    "window_bg", "titlebar_bg", "sidebar_bg", "content_bg", "card_bg", "bar_bg", "tile_bg", "tile_hover", "border", "divider", "text",
    "text_secondary", "text_tertiary", "accent", "accent_text", "hover", "pressed", "selection", "selection_border", "tab_active",
    "danger",
];

/// The text of a theme file: UTF-8, or UTF-16 with its byte order mark, which Windows PowerShell's `>` writes. A byte order mark
/// is dropped. Issue 997: a theme.toml written that way was read as no file at all, without a word in the log. Pure.
pub fn toml_text(bytes: &[u8]) -> Option<String> {
    let units = |be: bool| bytes[2..].chunks_exact(2).map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<u16>>();
    match bytes {
        [0xFF, 0xFE, ..] => String::from_utf16(&units(false)).ok(),
        [0xFE, 0xFF, ..] => String::from_utf16(&units(true)).ok(),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    }
}

/// `[dark]` and `[light]` of a `theme.toml`. Pure.
pub fn parse_colors(text: &str) -> Result<(Vec<(String, Hsla)>, Vec<(String, Hsla)>), String> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let part = |key: &str| -> Vec<(String, Hsla)> {
        let Some(toml::Value::Table(t)) = table.get(key) else { return Vec::new() };
        t.iter()
            .filter(|(k, _)| {
                let known = COLOR_KEYS.contains(&k.as_str());
                if !known {
                    log::warn!("theme: {key}.{k} is no colour key of the palette (docs/themes.md lists them)");
                }
                known
            })
            .filter_map(|(k, v)| match v.as_str().and_then(parse_hex) {
                Some(c) => Some((k.clone(), c)),
                None => {
                    log::warn!("theme: {key}.{k} is no #RRGGBB colour");
                    None
                }
            })
            .collect()
    };
    Ok((part("dark"), part("light")))
}

/// `#RRGGBB` or `#RRGGBBAA`. Pure.
pub fn parse_hex(s: &str) -> Option<Hsla> {
    let h = s.trim().strip_prefix('#')?;
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some(gpui_kit::rgb(v).into()),
        8 => Some(gpui_kit::rgba(v).into()),
        _ => None,
    }
}

