//! A PDF's pages as pictures through Windows' own PDF engine (`rf_win::look::pdf`, Windows.Data.Pdf): the same engine draws the
//! pages of the Tools window.

use std::path::{Path, PathBuf};

use crate::{ImageFormat, Progress, ToolError};

/// Opens a PDF for drawing (a password is asked by the caller when this says one is needed).
pub fn open(path: &Path, password: Option<&str>) -> Result<rf_win::look::pdf::Pdf, ToolError> {
    rf_win::look::pdf::Pdf::open(path, password).map_err(|e| match e.downcast_ref::<rf_win::look::pdf::PdfError>() {
        Some(rf_win::look::pdf::PdfError::Password) => ToolError::Password(path.to_path_buf()),
        _ => ToolError::Unreadable(path.to_path_buf(), format!("{e:#}")),
    })
}

/// A drawn page as an RGBA picture (Windows gives BGRA).
pub fn to_rgba(bgra: rf_win::thumbs::Bgra) -> Option<image::RgbaImage> {
    let mut data = bgra.data;
    for px in data.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    image::RgbaImage::from_raw(bgra.width, bgra.height, data)
}

/// Every page as a picture at `dpi` (capped by the engine's widest page), into `dir` (made): `<name> 001.png`...
pub fn pdf_to_images(file: &Path, format: ImageFormat, dpi: u32, dir: &Path, p: &Progress) -> Result<Vec<PathBuf>, ToolError> {
    let pdf = open(file, None)?;
    let n = pdf.page_count();
    std::fs::create_dir_all(dir).map_err(|e| ToolError::Write(dir.to_path_buf(), e.to_string()))?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let width = n.to_string().len().max(3);
    let mut made = Vec::new();
    for i in 0..n {
        p.step(i as usize, n as usize)?;
        let (w, _) = pdf.page_size(i).map_err(|e| ToolError::Unreadable(file.to_path_buf(), format!("{e:#}")))?;
        let px = ((w * dpi as f32 / 96.0).round() as u32).clamp(16, rf_win::look::pdf::MAX_WIDTH);
        let bgra = pdf.render(i, px).map_err(|e| ToolError::Unreadable(file.to_path_buf(), format!("{e:#}")))?;
        let img = to_rgba(bgra).ok_or_else(|| ToolError::Other("a page could not be drawn".into()))?;
        let out = dir.join(format!("{stem} {:0width$}.{}", i + 1, format.ext()));
        let saved = match format {
            ImageFormat::Png => img.save(&out),
            ImageFormat::Jpg => image::DynamicImage::ImageRgba8(img).to_rgb8().save(&out),
        };
        saved.map_err(|e| ToolError::Write(out.clone(), e.to_string()))?;
        made.push(out);
    }
    p.step(1, 1)?;
    Ok(made)
}
