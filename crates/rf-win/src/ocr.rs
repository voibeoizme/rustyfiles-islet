//! Text from a picture through Windows' own recognizer (Windows.Media.Ocr): free, on this PC, nothing is sent. It reads the languages
//! whose OCR pack Windows has: Vietnamese needs Vietnamese added in Settings › Time & language › Language & region.
//!
//! WinRT calls block: a worker thread only.

use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::core::HSTRING;

use crate::thumbs::Bgra;

fn ensure_apartment() {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

/// The languages Windows can read (BCP-47 tags: "vi", "en-US"...).
pub fn languages() -> Vec<String> {
    ensure_apartment();
    OcrEngine::AvailableRecognizerLanguages()
        .map(|v| v.into_iter().filter_map(|l| l.LanguageTag().ok()).map(|t| t.to_string()).collect())
        .unwrap_or_default()
}

/// Whether Windows can read Vietnamese.
pub fn reads_vietnamese() -> bool {
    languages().iter().any(|t| t.eq_ignore_ascii_case("vi") || t.to_ascii_lowercase().starts_with("vi-"))
}

/// The engine: Vietnamese when Windows has it, else the user's languages.
fn engine() -> anyhow::Result<OcrEngine> {
    if let Some(vi) = languages().into_iter().find(|t| t.eq_ignore_ascii_case("vi") || t.to_ascii_lowercase().starts_with("vi-")) {
        if let Ok(e) = Language::CreateLanguage(&HSTRING::from(vi)).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)) {
            return Ok(e);
        }
    }
    OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| anyhow::anyhow!("Windows has no text recognizer for your languages: {e}"))
}

/// The text in a picture, a line a line ("" when there is none).
pub fn recognize(picture: &Bgra) -> anyhow::Result<String> {
    ensure_apartment();
    let engine = engine()?;
    // a picture bigger than the engine takes is made smaller (its longest side)
    let max = OcrEngine::MaxImageDimension().unwrap_or(10_000).max(1);
    let shrunk;
    let pic = if picture.width.max(picture.height) > max {
        let img = image::RgbaImage::from_raw(picture.width, picture.height, picture.data.clone()).ok_or_else(|| anyhow::anyhow!("the picture's size"))?;
        let r = image::DynamicImage::ImageRgba8(img).resize(max, max, image::imageops::FilterType::Triangle).to_rgba8();
        shrunk = Bgra { width: r.width(), height: r.height(), data: r.into_raw() };
        &shrunk
    } else {
        picture
    };
    let writer = DataWriter::new()?;
    writer.WriteBytes(&pic.data)?;
    let buffer = writer.DetachBuffer()?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, pic.width as i32, pic.height as i32)?;
    let result = engine.RecognizeAsync(&bitmap).and_then(|op| op.join())?;
    let mut out = Vec::new();
    for line in result.Lines()? {
        out.push(line.Text()?.to_string());
    }
    Ok(out.join("\n"))
}
