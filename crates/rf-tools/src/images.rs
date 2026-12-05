//! Pictures: read (the `image` crate; HEIC, HEIF and AVIF through Windows' own decoders), turned upright by their EXIF, written in
//! another format, made smaller.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::{DynamicImage, ImageDecoder, ImageReader};

use crate::{Progress, ToolError, output_path};

/// A format to write a picture in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Jpg,
    Png,
    Webp,
    Bmp,
    Tiff,
}

impl Out {
    pub const ALL: [Out; 5] = [Out::Jpg, Out::Png, Out::Webp, Out::Bmp, Out::Tiff];

    pub fn ext(self) -> &'static str {
        match self {
            Out::Jpg => "jpg",
            Out::Png => "png",
            Out::Webp => "webp",
            Out::Bmp => "bmp",
            Out::Tiff => "tiff",
        }
    }

    /// The format a file is written in now (by its extension), to keep it when only the size changes.
    pub fn of(path: &Path) -> Option<Out> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Some(Out::Jpg),
            "png" => Some(Out::Png),
            "webp" => Some(Out::Webp),
            "bmp" => Some(Out::Bmp),
            "tif" | "tiff" => Some(Out::Tiff),
            _ => None,
        }
    }
}

/// How much smaller [`shrink`] makes a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// As it is (only the quality changes).
    Same,
    /// This percent of each side.
    Percent(u32),
    /// The longest side at most this many pixels.
    Longest(u32),
}

impl Size {
    /// The new size of a `w` × `h` picture (never bigger).
    pub fn apply(self, w: u32, h: u32) -> (u32, u32) {
        let k = match self {
            Size::Same => 1.0,
            Size::Percent(p) => (p.clamp(1, 100) as f64) / 100.0,
            Size::Longest(m) => (m.max(1) as f64 / w.max(h).max(1) as f64).min(1.0),
        };
        (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1))
    }
}

/// Reads a picture, upright (its EXIF orientation applied).
pub fn load(path: &Path) -> Result<DynamicImage, ToolError> {
    let bad = |e: String| ToolError::Unreadable(path.to_path_buf(), e);
    let bytes = std::fs::read(path).map_err(|e| bad(e.to_string()))?;
    let read = || -> Result<DynamicImage, String> {
        let mut decoder = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?.into_decoder().map_err(|e| e.to_string())?;
        let orientation = decoder.orientation().ok();
        let mut img = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
        if let Some(o) = orientation {
            img.apply_orientation(o);
        }
        Ok(img)
    };
    match read() {
        Ok(img) => Ok(img),
        #[cfg(windows)]
        Err(first) => {
            // HEIC, HEIF, AVIF...: Windows' decoders (turned upright already)
            let d = rf_win::look::decode::decode_full(path, 16_384).map_err(|_| bad(first))?;
            let (bgra, _) = d.frames.into_iter().next().ok_or_else(|| bad("no picture".into()))?;
            let mut data = bgra.data;
            for px in data.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            image::RgbaImage::from_raw(bgra.width, bgra.height, data).map(DynamicImage::ImageRgba8).ok_or_else(|| bad("the picture's size".into()))
        }
        #[cfg(not(windows))]
        Err(e) => Err(bad(e)),
    }
}

/// The picture on white (for a format without transparency).
pub fn on_white(img: &DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = image::RgbImage::new(w, h);
    for (o, px) in out.pixels_mut().zip(rgba.pixels()) {
        let a = px[3] as u32;
        for c in 0..3 {
            o[c] = ((px[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
        }
    }
    out
}

/// Writes `img` as `fmt` (`quality`: JPEG's, 1 to 100) to `out`.
pub fn save(img: &DynamicImage, fmt: Out, quality: u8, out: &Path) -> Result<(), ToolError> {
    let fail = |e: String| ToolError::Write(out.to_path_buf(), e);
    let mut bytes = Vec::new();
    let mut cur = Cursor::new(&mut bytes);
    match fmt {
        Out::Jpg => {
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cur, quality.clamp(1, 100));
            on_white(img).write_with_encoder(enc).map_err(|e| fail(e.to_string()))?
        }
        Out::Png => img.write_to(&mut cur, image::ImageFormat::Png).map_err(|e| fail(e.to_string()))?,
        Out::Webp => DynamicImage::ImageRgba8(img.to_rgba8()).write_to(&mut cur, image::ImageFormat::WebP).map_err(|e| fail(e.to_string()))?,
        Out::Bmp => DynamicImage::ImageRgb8(on_white(img)).write_to(&mut cur, image::ImageFormat::Bmp).map_err(|e| fail(e.to_string()))?,
        Out::Tiff => img.write_to(&mut cur, image::ImageFormat::Tiff).map_err(|e| fail(e.to_string()))?,
    }
    let tmp = out.with_extension(format!("{}.part", fmt.ext()));
    std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, out)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        fail(e.to_string())
    })
}

/// Each picture in another format, beside it (`<name>.<ext>`, or `<name> (2).<ext>` when that is taken).
pub fn convert(files: &[PathBuf], fmt: Out, quality: u8, p: &Progress) -> Result<Vec<PathBuf>, ToolError> {
    let mut made = Vec::new();
    for (i, f) in files.iter().enumerate() {
        p.step(i, files.len())?;
        let img = load(f)?;
        let out = output_path(f, "", fmt.ext());
        save(&img, fmt, quality, &out)?;
        made.push(out);
    }
    p.step(1, 1)?;
    Ok(made)
}

/// Each picture smaller (its size and its JPEG quality), in its own format when it can be written, else as JPEG; named
/// `<name> (<note>).<ext>`.
pub fn shrink(files: &[PathBuf], size: Size, quality: u8, note: &str, p: &Progress) -> Result<Vec<PathBuf>, ToolError> {
    let mut made = Vec::new();
    for (i, f) in files.iter().enumerate() {
        p.step(i, files.len())?;
        let img = load(f)?;
        let (w, h) = size.apply(img.width(), img.height());
        let img = if (w, h) == (img.width(), img.height()) { img } else { img.resize_exact(w, h, image::imageops::FilterType::Lanczos3) };
        let fmt = Out::of(f).unwrap_or(Out::Jpg);
        let out = output_path(f, note, fmt.ext());
        save(&img, fmt, quality, &out)?;
        made.push(out);
    }
    p.step(1, 1)?;
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn sizes_only_shrink() {
        assert_eq!(Size::Same.apply(400, 300), (400, 300));
        assert_eq!(Size::Percent(50).apply(400, 300), (200, 150));
        assert_eq!(Size::Longest(200).apply(400, 300), (200, 150));
        assert_eq!(Size::Longest(2000).apply(400, 300), (400, 300));
    }

    #[test]
    fn pictures_change_format_and_shrink_beside_the_original() {
        let dir = std::env::temp_dir().join(format!("rf-tools-pics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("a.png");
        image::RgbaImage::from_fn(640, 480, |x, y| image::Rgba([(x % 256) as u8, (y % 256) as u8, 90, if x < 10 { 0 } else { 255 }])).save(&png).unwrap();
        let cancel = AtomicBool::new(false);
        let p = Progress { report: &|_| {}, cancel: &cancel };
        let made = convert(&[png.clone()], Out::Jpg, 80, &p).unwrap();
        assert_eq!(made, vec![dir.join("a.jpg")]);
        let jpg = image::open(&made[0]).unwrap();
        assert_eq!((jpg.width(), jpg.height()), (640, 480));
        assert!(jpg.to_rgb8().get_pixel(0, 0)[2] > 200, "transparent became white");
        let again = convert(&[png.clone()], Out::Jpg, 80, &p).unwrap();
        assert_eq!(again, vec![dir.join("a (2).jpg")]);
        for fmt in Out::ALL {
            let out = dir.join(format!("x.{}", fmt.ext()));
            save(&load(&png).unwrap(), fmt, 80, &out).unwrap();
            assert!(image::open(&out).is_ok(), "{fmt:?}");
        }
        let small = shrink(&[png], Size::Percent(50), 80, "smaller", &p).unwrap();
        assert_eq!(small, vec![dir.join("a (smaller).png")]);
        assert_eq!(image::image_dimensions(&small[0]).unwrap(), (320, 240));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
