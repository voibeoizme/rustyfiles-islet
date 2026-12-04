//! Marks drawn on a screenshot (Islet's annotation: pen, highlighter, arrow, box, text), put into the picture with GDI+ (smooth lines,
//! the arrow's head, ClearType-free text that reads well on a picture). The marks are in the picture's pixels.

use windows::Win32::Graphics::GdiPlus::{
    FontStyleBold, GdipCreateBitmapFromScan0, GdipCreateFont, GdipCreateFontFamilyFromName, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteFont,
    GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeletePen, GdipDisposeImage, GdipDrawLine, GdipDrawLines, GdipDrawRectangle, GdipDrawString,
    GdipGetImageGraphicsContext, GdipSetPenEndCap, GdipSetPenLineJoin, GdipSetPenStartCap, GdipSetSmoothingMode, GdipSetTextRenderingHint, GpBitmap, GpBrush,
    GpFont, GpFontFamily, GpGraphics, GpImage, GpPen, GpSolidFill, LineCapArrowAnchor, LineCapRound, LineJoinRound, PointF, RectF, SmoothingModeAntiAlias, Status,
    TextRenderingHintAntiAlias, UnitPixel,
};
use windows::core::PCWSTR;

/// One mark. Colours are 0xAARRGGBB.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A free line (the pen; `highlight`: the marker, wide and see-through, drawn under the others).
    Line { points: Vec<(f32, f32)>, color: u32, width: f32, highlight: bool },
    Arrow { from: (f32, f32), to: (f32, f32), color: u32, width: f32 },
    Box { a: (f32, f32), b: (f32, f32), color: u32, width: f32 },
    /// Text with its top left at `at`; `size` in px.
    Text { at: (f32, f32), text: String, color: u32, size: f32 },
}

/// PixelFormat32bppARGB.
const ARGB: i32 = 0x0026_200A;

/// The PNG `png` with `marks` drawn on it, as a PNG.
pub fn render(png: &[u8], marks: &[Mark]) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgba8();
    let (w, h) = img.dimensions();
    // RGBA -> BGRA, the order GDI+ keeps a 32-bit ARGB pixel in memory
    let mut px: Vec<u8> = img.into_raw();
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    crate::thumbs::keep_gdiplus_alive();
    unsafe { draw(&mut px, w as i32, h as i32, marks)? };
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    let out = image::RgbaImage::from_raw(w, h, px).ok_or("the picture's size")?;
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(out).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn ok(s: Status, what: &str) -> Result<(), String> {
    if s == Status(0) { Ok(()) } else { Err(format!("{what}: GDI+ {}", s.0)) }
}

/// A pen, rounded at its ends and joins; with an arrow's head at its end.
unsafe fn pen(color: u32, width: f32, arrow: bool) -> Result<*mut GpPen, String> {
    let mut p: *mut GpPen = std::ptr::null_mut();
    unsafe {
        ok(GdipCreatePen1(color, width, UnitPixel, &mut p), "pen")?;
        let _ = GdipSetPenStartCap(p, LineCapRound);
        let _ = GdipSetPenEndCap(p, if arrow { LineCapArrowAnchor } else { LineCapRound });
        let _ = GdipSetPenLineJoin(p, LineJoinRound);
    }
    Ok(p)
}

unsafe fn draw(px: &mut [u8], w: i32, h: i32, marks: &[Mark]) -> Result<(), String> {
    let mut bmp: *mut GpBitmap = std::ptr::null_mut();
    unsafe {
        ok(GdipCreateBitmapFromScan0(w, h, w * 4, ARGB, Some(px.as_mut_ptr() as *const u8), &mut bmp), "bitmap")?;
        let mut g: *mut GpGraphics = std::ptr::null_mut();
        if let Err(e) = ok(GdipGetImageGraphicsContext(bmp as *mut GpImage, &mut g), "graphics") {
            let _ = GdipDisposeImage(bmp as *mut GpImage);
            return Err(e);
        }
        let _ = GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        let _ = GdipSetTextRenderingHint(g, TextRenderingHintAntiAlias);
        // the marker first: it lies under the pen, the arrows and the text
        let order = marks.iter().filter(|m| matches!(m, Mark::Line { highlight: true, .. })).chain(marks.iter().filter(|m| !matches!(m, Mark::Line { highlight: true, .. })));
        for m in order {
            match m {
                Mark::Line { points, color, width, .. } if points.len() >= 2 => {
                    if let Ok(p) = pen(*color, *width, false) {
                        let pts: Vec<PointF> = points.iter().map(|&(x, y)| PointF { X: x, Y: y }).collect();
                        let _ = GdipDrawLines(g, p, pts.as_ptr(), pts.len() as i32);
                        let _ = GdipDeletePen(p);
                    }
                }
                Mark::Line { points, color, width, .. } if points.len() == 1 => {
                    // a dot
                    if let Ok(p) = pen(*color, *width, false) {
                        let (x, y) = points[0];
                        let _ = GdipDrawLine(g, p, x, y, x + 0.1, y);
                        let _ = GdipDeletePen(p);
                    }
                }
                Mark::Arrow { from, to, color, width } => {
                    if let Ok(p) = pen(*color, *width, true) {
                        let _ = GdipDrawLine(g, p, from.0, from.1, to.0, to.1);
                        let _ = GdipDeletePen(p);
                    }
                }
                Mark::Box { a, b, color, width } => {
                    if let Ok(p) = pen(*color, *width, false) {
                        let (x, y) = (a.0.min(b.0), a.1.min(b.1));
                        let _ = GdipDrawRectangle(g, p, x, y, (a.0 - b.0).abs(), (a.1 - b.1).abs());
                        let _ = GdipDeletePen(p);
                    }
                }
                Mark::Text { at, text, color, size } if !text.is_empty() => {
                    let name: Vec<u16> = "Segoe UI".encode_utf16().chain(std::iter::once(0)).collect();
                    let mut fam: *mut GpFontFamily = std::ptr::null_mut();
                    if GdipCreateFontFamilyFromName(PCWSTR(name.as_ptr()), std::ptr::null_mut(), &mut fam) != Status(0) {
                        continue;
                    }
                    let mut font: *mut GpFont = std::ptr::null_mut();
                    if GdipCreateFont(fam, *size, FontStyleBold.0, UnitPixel, &mut font) == Status(0) {
                        let mut brush: *mut GpSolidFill = std::ptr::null_mut();
                        if GdipCreateSolidFill(*color, &mut brush) == Status(0) {
                            let wide: Vec<u16> = text.encode_utf16().collect();
                            let rect = RectF { X: at.0, Y: at.1, Width: (w as f32 - at.0).max(1.0), Height: (h as f32 - at.1).max(1.0) };
                            let _ = GdipDrawString(g, PCWSTR(wide.as_ptr()), wide.len() as i32, font, &rect, std::ptr::null(), brush as *const GpBrush);
                            let _ = GdipDeleteBrush(brush as *mut GpBrush);
                        }
                        let _ = GdipDeleteFont(font);
                    }
                    let _ = GdipDeleteFontFamily(fam);
                }
                _ => {}
            }
        }
        let _ = GdipDeleteGraphics(g);
        let _ = GdipDisposeImage(bmp as *mut GpImage);
    }
    Ok(())
}
