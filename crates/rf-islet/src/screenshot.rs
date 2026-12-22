//! Islet keeps the unedited frame in memory until the user accepts the selection.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::RenderImage;
use rf_core::desktop::geom::Rect;
use rf_win::snip::{clip, encode::Formats, frame::{Frame, Part, crop_parts}, save};

pub fn pipe_requested(out: Option<&Path>) -> bool {
    out == Some(Path::new("-"))
}

pub fn pipe_selection(parts: &[Part<'_>], region: Rect) {
    if let Some(frame) = crop_parts(parts, region) {
        let mut pipe = std::io::stdout().lock();
        let result = write_frame(&mut pipe, region, &frame).and_then(|_| pipe.flush());
        if let Err(e) = result { log::warn!("Islet capture: {e}"); }
    }
}

fn write_frame(pipe: &mut impl Write, region: Rect, frame: &Frame) -> std::io::Result<()> {
    pipe.write_all(b"ISLT")?;
    for n in [region.left, region.top, region.right, region.bottom] {
        pipe.write_all(&n.to_le_bytes())?;
    }
    pipe.write_all(&frame.bgra)
}

fn unpack(mut bytes: Vec<u8>) -> Option<(Rect, Frame)> {
    if bytes.len() < 20 || !bytes.starts_with(b"ISLT") { return None; }
    let n = |i: usize| i32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let region = Rect::new(n(4), n(8), n(12), n(16));
    let width = region.right.checked_sub(region.left)?;
    let height = region.bottom.checked_sub(region.top)?;
    if width <= 0 || height <= 0 || (width as usize).checked_mul(height as usize)?.checked_mul(4)? != bytes.len() - 20 {
        return None;
    }
    bytes.drain(..20);
    Some((region, Frame { width: width as u32, height: height as u32, bgra: bytes }))
}

#[derive(Clone)]
pub(crate) struct Shot {
    pub region: Rect,
    pub image: Arc<RenderImage>,
    pub path: Option<PathBuf>,
    pub copied: bool,
    pub save_failed: bool,
}

impl std::fmt::Debug for Shot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shot").field("region", &self.region).field("path", &self.path).finish()
    }
}

impl PartialEq for Shot {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.image, &other.image) && self.path == other.path
    }
}

impl Shot {
    pub fn read(bytes: Vec<u8>) -> Result<Self, String> {
        let (region, frame) = unpack(bytes).ok_or("Invalid capture")?;
        Self::new(region, frame)
    }

    fn new(region: Rect, frame: Frame) -> Result<Self, String> {
        let pixels = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra).ok_or("Invalid pixels")?;
        Ok(Self { region, image: Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])), path: None, copied: false, save_failed: false })
    }

    pub fn frame(&self) -> Frame {
        Frame { width: self.region.width() as u32, height: self.region.height() as u32, bgra: self.image.as_bytes(0).unwrap().to_vec() }
    }

    pub fn finish(self, marks: &[rf_win::annotate::Mark], autosave: bool) -> Result<Self, String> {
        let mut frame = self.frame();
        rf_win::annotate::apply(&mut frame.bgra, frame.width, frame.height, marks)?;
        let formats = Formats::of(&frame);
        let mut shot = Self::new(self.region, frame)?;
        shot.copied = clip::SystemClipboard::new().and_then(|mut c| clip::write(&mut c, &formats)).is_ok();
        if autosave {
            shot.path = save_picture(&formats.png).ok();
            shot.save_failed = shot.path.is_none();
        }
        Ok(shot)
    }
}

pub(crate) fn save_picture(png: &[u8]) -> Result<PathBuf, String> {
    let dir = save::screenshots_dir().ok_or("No Screenshots folder")?;
    save::save_png(&dir, png, "Screenshot", &save::local_time()).map_err(|e| e.to_string())
}

#[test]
fn a_selection_on_a_left_monitor_survives_the_pipe_and_truncation_is_rejected() {
    let r = Rect::new(-19, 20, -10, 23);
    let f = Frame::filled(9, 3, [1, 2, 3, 255]);
    let mut bytes = Vec::new();
    write_frame(&mut bytes, r, &f).unwrap();
    assert_eq!(unpack(bytes.clone()), Some((r, f)));
    bytes.pop();
    assert!(unpack(bytes).is_none());
    assert!(unpack(vec![]).is_none());
}
