//! PDF work with lopdf: every tool that changes pages is one [`assemble`] (the picked pages of one or more PDFs, in order, each turned),
//! compressing re-encodes the pictures inside, and pictures become pages.

use std::collections::{BTreeMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::{DynamicImage, GenericImageView, ImageFormat as Fmt};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

use crate::{Progress, ToolError};

/// One page of the result: which page of the source (from 1) and how many quarter turns clockwise to add.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PagePick {
    pub page: u32,
    pub turns: i32,
}

/// How hard [`compress`] works on the pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Low,
    Medium,
    High,
}

impl Level {
    /// The longest side a picture keeps, and the JPEG quality.
    pub fn params(self) -> (u32, u8) {
        match self {
            Level::Low => (2400, 85),
            Level::Medium => (1600, 70),
            Level::High => (1100, 50),
        }
    }
}

/// The page a picture goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paper {
    A4,
    /// As big as the picture (at 96 dots an inch).
    Fit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    /// Landscape for a wide picture, portrait for the others.
    Auto,
    Portrait,
    Landscape,
}

/// How pictures are laid on pages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub paper: Paper,
    pub orientation: Orientation,
    /// The margin, millimetres.
    pub margin_mm: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Layout { paper: Paper::A4, orientation: Orientation::Auto, margin_mm: 10.0 }
    }
}

/// A4 in points.
pub const A4: (f32, f32) = (595.28, 841.89);

/// Opens a PDF. One that needs a password is refused (lopdf cannot read it); one locked only against changes opens as it is read.
pub fn open(path: &Path) -> Result<Document, ToolError> {
    let doc = Document::load(path).map_err(|e| ToolError::Unreadable(path.to_path_buf(), e.to_string()))?;
    check(doc, path)
}

/// [`open`] from bytes (`path` names it in errors).
pub fn open_mem(bytes: &[u8], path: &Path) -> Result<Document, ToolError> {
    let doc = Document::load_mem(bytes).map_err(|e| ToolError::Unreadable(path.to_path_buf(), e.to_string()))?;
    check(doc, path)
}

fn check(mut doc: Document, path: &Path) -> Result<Document, ToolError> {
    if doc.trailer.get(b"Encrypt").is_ok() {
        if doc.encryption_state.is_none() {
            return Err(ToolError::Password(path.to_path_buf()));
        }
        // (read with the empty password: what was read is plain now, and the result is written plain)
        doc.trailer.remove(b"Encrypt");
        doc.encryption_state = None;
    }
    if doc.get_pages().is_empty() {
        return Err(ToolError::Unreadable(path.to_path_buf(), "no pages".into()));
    }
    Ok(doc)
}

/// The page count of a PDF.
pub fn page_count(path: &Path) -> Result<u32, ToolError> {
    Ok(open(path)?.get_pages().len() as u32)
}

/// What a page takes from the page tree above it when it does not say itself.
const INHERITED: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

/// Writes the inherited attributes into each page, so a page can leave its tree.
fn materialize(doc: &mut Document) {
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for id in pages {
        let mut found: Vec<(&[u8], Object)> = Vec::new();
        let Ok(page) = doc.get_dictionary(id) else { continue };
        let mut parent = page.get(b"Parent").and_then(Object::as_reference).ok();
        let mut seen = HashSet::new();
        while let Some(pid) = parent {
            if !seen.insert(pid) {
                break;
            }
            let Ok(node) = doc.get_dictionary(pid) else { break };
            for key in INHERITED {
                if page.get(key).is_err() && !found.iter().any(|(k, _)| *k == key) {
                    if let Ok(v) = node.get(key) {
                        found.push((key, v.clone()));
                    }
                }
            }
            parent = node.get(b"Parent").and_then(Object::as_reference).ok();
        }
        if let Ok(page) = doc.get_dictionary_mut(id) {
            for (k, v) in found {
                page.set(k, v);
            }
            if page.get(b"MediaBox").is_err() {
                page.set("MediaBox", vec![0.into(), 0.into(), A4.0.into(), A4.1.into()]);
            }
        }
    }
}

/// The quarter turns as a /Rotate value.
fn rotation(current: i64, turns: i32) -> i64 {
    let q = (current / 90 + turns as i64).rem_euclid(4);
    q * 90
}

/// A new PDF of the picked pages: `picks` are (which document, the page in it from 1, turns). A page picked twice is copied.
pub fn assemble(mut docs: Vec<Document>, picks: &[(usize, PagePick)]) -> Result<Document, ToolError> {
    let mut out = Document::with_version("1.7");
    let mut next = 1u32;
    let mut maps: Vec<BTreeMap<u32, ObjectId>> = Vec::new();
    for doc in &mut docs {
        doc.renumber_objects_with(next);
        materialize(doc);
        maps.push(doc.get_pages());
        next = doc.max_id + 1;
        out.objects.append(&mut doc.objects);
    }
    let pages_id: ObjectId = (next, 0);
    next += 1;
    let mut kids = Vec::new();
    let mut used = HashSet::new();
    let mut originals: std::collections::HashMap<ObjectId, Dictionary> = Default::default();
    for &(d, pick) in picks {
        let id = *maps
            .get(d)
            .and_then(|m| m.get(&pick.page))
            .ok_or_else(|| ToolError::Other(format!("no page {} in document {}", pick.page, d + 1)))?;
        // (from the page as it came: a page picked again starts from its own rotation, not the first pick's)
        let mut page = match originals.get(&id) {
            Some(d) => d.clone(),
            None => {
                let d = out.get_dictionary(id).map_err(|e| ToolError::Other(e.to_string()))?.clone();
                originals.insert(id, d.clone());
                d
            }
        };
        let rot = page.get(b"Rotate").and_then(Object::as_i64).unwrap_or(0);
        page.set("Rotate", rotation(rot, pick.turns));
        page.set("Parent", pages_id);
        let id = if used.insert(id) {
            id
        } else {
            let copy = (next, 0);
            next += 1;
            copy
        };
        out.objects.insert(id, Object::Dictionary(page));
        kids.push(Object::Reference(id));
    }
    if kids.is_empty() {
        return Err(ToolError::Other("no pages".into()));
    }
    let count = kids.len() as i64;
    out.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let catalog = (next, 0);
    out.objects.insert(catalog, Object::Dictionary(dictionary! { "Type" => "Catalog", "Pages" => pages_id }));
    out.max_id = next;
    out.trailer = Dictionary::new();
    out.trailer.set("Root", catalog);
    out.prune_objects();
    Ok(out)
}

/// Writes `doc` to `out` (through a temporary file beside it, so a failure leaves nothing half written).
pub fn save(doc: &mut Document, out: &Path) -> Result<(), ToolError> {
    let tmp = out.with_extension("pdf.part");
    let mut write = || -> std::io::Result<()> {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        doc.save_modern(&mut f).map_err(std::io::Error::other)?;
        use std::io::Write;
        f.flush()?;
        drop(f);
        std::fs::rename(&tmp, out)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        ToolError::Write(out.to_path_buf(), e.to_string())
    })
}

/// Every page of every file, in order.
pub fn merge(files: &[PathBuf], out: &Path, p: &Progress) -> Result<(), ToolError> {
    let mut docs = Vec::new();
    let mut picks = Vec::new();
    for (i, f) in files.iter().enumerate() {
        p.step(i, files.len() + 1)?;
        let doc = open(f)?;
        for n in 1..=doc.get_pages().len() as u32 {
            picks.push((i, PagePick { page: n, turns: 0 }));
        }
        docs.push(doc);
    }
    let mut doc = assemble(docs, &picks)?;
    p.step(files.len(), files.len() + 1)?;
    save(&mut doc, out)?;
    p.step(1, 1)
}

/// One PDF a range, or one a page with no ranges, into `dir` (made), named `<name> 1-3.pdf` or `<name> 004.pdf`.
pub fn split(file: &Path, ranges: &[(u32, u32)], dir: &Path, p: &Progress) -> Result<Vec<PathBuf>, ToolError> {
    let doc = open(file)?;
    let n = doc.get_pages().len() as u32;
    let ranges: Vec<(u32, u32)> = if ranges.is_empty() { (1..=n).map(|i| (i, i)).collect() } else { ranges.to_vec() };
    std::fs::create_dir_all(dir).map_err(|e| ToolError::Write(dir.to_path_buf(), e.to_string()))?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let width = n.to_string().len().max(3);
    let mut made = Vec::new();
    for (i, &(a, b)) in ranges.iter().enumerate() {
        p.step(i, ranges.len())?;
        if a == 0 || b < a || b > n {
            return Err(ToolError::Other(format!("pages {a}-{b} are not in a PDF of {n} pages")));
        }
        let picks: Vec<(usize, PagePick)> = (a..=b).map(|page| (0, PagePick { page, turns: 0 })).collect();
        let mut part = assemble(vec![doc.clone()], &picks)?;
        let name = if a == b { format!("{stem} {a:0width$}.pdf") } else { format!("{stem} {a}-{b}.pdf") };
        let out = dir.join(name);
        save(&mut part, &out)?;
        made.push(out);
    }
    p.step(1, 1)?;
    Ok(made)
}

/// The pages in a new order, turned, some left out.
pub fn arrange(file: &Path, pages: &[PagePick], out: &Path, p: &Progress) -> Result<(), ToolError> {
    p.step(0, 2)?;
    let doc = open(file)?;
    let picks: Vec<(usize, PagePick)> = pages.iter().map(|&pp| (0, pp)).collect();
    let mut doc = assemble(vec![doc], &picks)?;
    p.step(1, 2)?;
    save(&mut doc, out)?;
    p.step(1, 1)
}

/// What a picture in the PDF is, when it is one [`compress`] can re-encode.
fn plain_picture(s: &Stream) -> Option<DynamicImage> {
    let d = &s.dict;
    if d.get(b"Subtype").and_then(Object::as_name).ok()? != b"Image" {
        return None;
    }
    if d.get(b"ImageMask").and_then(Object::as_bool).unwrap_or(false) || d.get(b"Decode").is_ok() {
        return None;
    }
    let cs = d.get(b"ColorSpace").and_then(Object::as_name).ok()?;
    if cs != b"DeviceRGB" && cs != b"DeviceGray" {
        return None;
    }
    let filter = match d.get(b"Filter") {
        Ok(Object::Name(n)) => Some(n.clone()),
        Ok(Object::Array(a)) if a.len() == 1 => a[0].as_name().ok().map(|n| n.to_vec()),
        Ok(_) => return None,
        Err(_) => None,
    };
    match filter.as_deref() {
        Some(b"DCTDecode") => image::load_from_memory_with_format(&s.content, Fmt::Jpeg).ok(),
        Some(b"FlateDecode") | None => {
            if d.get(b"DecodeParms").is_ok() || d.get(b"BitsPerComponent").and_then(Object::as_i64).ok()? != 8 {
                return None;
            }
            let w = d.get(b"Width").and_then(Object::as_i64).ok()? as u32;
            let h = d.get(b"Height").and_then(Object::as_i64).ok()? as u32;
            let raw = if filter.is_some() { s.decompressed_content().ok()? } else { s.content.clone() };
            if cs == b"DeviceRGB" {
                image::RgbImage::from_raw(w, h, raw).map(DynamicImage::ImageRgb8)
            } else {
                image::GrayImage::from_raw(w, h, raw).map(DynamicImage::ImageLuma8)
            }
        }
        _ => None,
    }
}

fn jpeg(img: &DynamicImage, quality: u8) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    match img {
        DynamicImage::ImageLuma8(g) => g.write_with_encoder(enc).ok()?,
        other => other.to_rgb8().write_with_encoder(enc).ok()?,
    }
    Some(buf)
}

/// Shrinks the pictures (to the level's longest side and JPEG quality; a picture is replaced only when the new one is smaller) and
/// packs the rest. A PDF of text hardly shrinks.
pub fn compress(file: &Path, level: Level, out: &Path, p: &Progress) -> Result<(), ToolError> {
    let mut doc = open(file)?;
    let (side, quality) = level.params();
    let ids: Vec<ObjectId> = doc.objects.iter().filter(|(_, o)| matches!(o, Object::Stream(s) if s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image"))).map(|(id, _)| *id).collect();
    for (i, id) in ids.iter().enumerate() {
        p.step(i, ids.len() + 1)?;
        let Some(Object::Stream(s)) = doc.objects.get(id) else { continue };
        let Some(img) = plain_picture(s) else { continue };
        let (w, h) = img.dimensions();
        if w < 16 || h < 16 {
            continue;
        }
        let img = if w.max(h) > side { img.resize(side, side, image::imageops::FilterType::Lanczos3) } else { img };
        let Some(bytes) = jpeg(&img, quality) else { continue };
        if bytes.len() >= s.content.len() {
            continue;
        }
        let (nw, nh) = img.dimensions();
        let gray = matches!(img, DynamicImage::ImageLuma8(_));
        let Some(Object::Stream(s)) = doc.objects.get_mut(id) else { continue };
        s.dict.set("Width", nw as i64);
        s.dict.set("Height", nh as i64);
        s.dict.set("BitsPerComponent", 8);
        s.dict.set("ColorSpace", if gray { "DeviceGray" } else { "DeviceRGB" });
        s.dict.set("Filter", "DCTDecode");
        s.dict.remove(b"DecodeParms");
        s.set_content(bytes);
        s.allows_compression = false;
    }
    doc.compress();
    doc.prune_objects();
    p.step(ids.len(), ids.len() + 1)?;
    save(&mut doc, out)?;
    p.step(1, 1)
}

/// The number of colour components a JPEG has (its frame header), `None` when it does not read as one.
pub fn jpeg_components(bytes: &[u8]) -> Option<u8> {
    if bytes.get(0..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut i = 2;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            return None;
        }
        let marker = bytes[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        // SOF0..SOF15, without DHT (C4), JPG (C8) and DAC (CC)
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            return bytes.get(i + 9).copied();
        }
        i += 2 + len;
    }
    None
}

/// A picture as a PDF image: a JPEG (gray or colour) goes in as it is, any other is decoded, laid on white and packed.
fn picture_stream(path: &Path) -> Result<(Stream, u32, u32), ToolError> {
    let bytes = std::fs::read(path).map_err(|e| ToolError::Unreadable(path.to_path_buf(), e.to_string()))?;
    let bad = |e: image::ImageError| ToolError::Unreadable(path.to_path_buf(), e.to_string());
    let fmt = image::guess_format(&bytes).unwrap_or(Fmt::Bmp);
    if fmt == Fmt::Jpeg {
        if let Some(c @ (1 | 3)) = jpeg_components(&bytes) {
            let (w, h) = image::ImageReader::with_format(Cursor::new(&bytes), Fmt::Jpeg).into_dimensions().map_err(bad)?;
            let dict = dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64,
                "ColorSpace" => if c == 1 { "DeviceGray" } else { "DeviceRGB" }, "BitsPerComponent" => 8, "Filter" => "DCTDecode",
            };
            return Ok((Stream::new(dict, bytes).with_compression(false), w, h));
        }
    }
    let _ = fmt;
    let img = crate::images::load(path)?;
    let (w, h) = img.dimensions();
    let rgba = img.to_rgba8();
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for px in rgba.pixels() {
        let a = px[3] as u32;
        for c in 0..3 {
            rgb.push(((px[c] as u32 * a + 255 * (255 - a)) / 255) as u8);
        }
    }
    let dict = dictionary! {
        "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64,
        "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
    };
    let mut s = Stream::new(dict, rgb);
    s.compress().map_err(|e| ToolError::Other(e.to_string()))?;
    Ok((s, w, h))
}

/// The page for a picture of `w` × `h` pixels, and where the picture goes on it (x, y, width, height), in points.
pub fn place(layout: Layout, w: u32, h: u32) -> ((f32, f32), (f32, f32, f32, f32)) {
    let m = layout.margin_mm.max(0.0) * 72.0 / 25.4;
    let (iw, ih) = (w.max(1) as f32 * 0.75, h.max(1) as f32 * 0.75);
    let page = match layout.paper {
        Paper::Fit => (iw + 2.0 * m, ih + 2.0 * m),
        Paper::A4 => {
            let wide = match layout.orientation {
                Orientation::Auto => w > h,
                Orientation::Portrait => false,
                Orientation::Landscape => true,
            };
            if wide { (A4.1, A4.0) } else { A4 }
        }
    };
    let (aw, ah) = ((page.0 - 2.0 * m).max(1.0), (page.1 - 2.0 * m).max(1.0));
    let k = (aw / iw).min(ah / ih);
    let (dw, dh) = (iw * k, ih * k);
    (page, ((page.0 - dw) / 2.0, (page.1 - dh) / 2.0, dw, dh))
}

/// One page a picture, in the given order.
pub fn images_to_pdf(files: &[PathBuf], layout: Layout, out: &Path, p: &Progress) -> Result<(), ToolError> {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let mut kids = Vec::new();
    for (i, f) in files.iter().enumerate() {
        p.step(i, files.len() + 1)?;
        let (stream, w, h) = picture_stream(f)?;
        let img = doc.add_object(stream);
        let (page, (x, y, dw, dh)) = place(layout, w, h);
        let content = format!("q {dw:.3} 0 0 {dh:.3} {x:.3} {y:.3} cm /Im0 Do Q").into_bytes();
        let content = doc.add_object(Stream::new(Dictionary::new(), content));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), page.0.into(), page.1.into()],
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => img } },
        });
        kids.push(Object::Reference(page));
    }
    let count = kids.len() as i64;
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    doc.compress();
    p.step(files.len(), files.len() + 1)?;
    save(&mut doc, out)?;
    p.step(1, 1)
}

/// One page's drawing (the "draw and sign" tool): the page (from 1) and a picture of the marks as the page is shown (turned as it
/// shows, the size of the page as drawn), transparent around them.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub page: u32,
    pub png: Vec<u8>,
}

/// A number in a PDF.
fn num(o: &Object) -> Option<f32> {
    o.as_float().ok().or_else(|| o.as_i64().ok().map(|i| i as f32))
}

/// The drawings laid over their pages, as pictures on top of what is there.
pub fn stamp(file: &Path, overlays: &[Overlay], out: &Path, p: &Progress) -> Result<(), ToolError> {
    let mut doc = open(file)?;
    materialize(&mut doc);
    let pages = doc.get_pages();
    let other = |e: lopdf::Error| ToolError::Other(e.to_string());
    for (n, ov) in overlays.iter().enumerate() {
        p.step(n, overlays.len() + 1)?;
        let Some(&page_id) = pages.get(&ov.page) else { continue };
        let page = doc.get_dictionary(page_id).map_err(other)?.clone();
        let rot = page.get(b"Rotate").and_then(Object::as_i64).unwrap_or(0).rem_euclid(360);
        let bx: Vec<f32> = page.get(b"CropBox").or_else(|_| page.get(b"MediaBox")).and_then(Object::as_array).map(|a| a.iter().filter_map(num).collect()).unwrap_or_default();
        let (x0, y0, x1, y1) = match bx.as_slice() {
            [a, b, c, d] => (a.min(*c), b.min(*d), a.max(*c), b.max(*d)),
            _ => (0.0, 0.0, A4.0, A4.1),
        };
        let shown = image::load_from_memory(&ov.png).map_err(|e| ToolError::Other(e.to_string()))?.to_rgba8();
        // the page as shown is the page turned clockwise by /Rotate: turn the drawing back
        let img = match rot {
            90 => image::imageops::rotate270(&shown),
            180 => image::imageops::rotate180(&shown),
            270 => image::imageops::rotate90(&shown),
            _ => shown,
        };
        let (w, h) = img.dimensions();
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        let mut alpha = Vec::with_capacity((w * h) as usize);
        for px in img.pixels() {
            rgb.extend_from_slice(&px.0[..3]);
            alpha.push(px[3]);
        }
        let mut mask = Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 }, alpha);
        let _ = mask.compress();
        let mask = doc.add_object(mask);
        let mut pic = Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "SMask" => mask },
            rgb,
        );
        let _ = pic.compress();
        let pic = doc.add_object(pic);
        let name = format!("IsletMk{}", ov.page);
        // the page's resources (its own dictionary, or the one it points to) get the picture
        let res_ref = page.get(b"Resources").and_then(Object::as_reference).ok();
        let mut res = match res_ref {
            Some(r) => doc.get_dictionary(r).map_err(other)?.clone(),
            None => page.get(b"Resources").and_then(Object::as_dict).cloned().unwrap_or_default(),
        };
        let xo_ref = res.get(b"XObject").and_then(Object::as_reference).ok();
        let mut xo = match xo_ref {
            Some(r) => doc.get_dictionary(r).map_err(other)?.clone(),
            None => res.get(b"XObject").and_then(Object::as_dict).cloned().unwrap_or_default(),
        };
        xo.set(name.as_bytes(), pic);
        match xo_ref {
            Some(r) => {
                doc.objects.insert(r, Object::Dictionary(xo));
            }
            None => res.set("XObject", xo),
        }
        let head = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
        let tail = doc.add_object(Stream::new(Dictionary::new(), format!("\nQ q {:.3} 0 0 {:.3} {x0:.3} {y0:.3} cm /{name} Do Q", x1 - x0, y1 - y0).into_bytes()));
        let mut contents = vec![Object::Reference(head)];
        match page.get(b"Contents") {
            Ok(Object::Array(a)) => contents.extend(a.iter().cloned()),
            Ok(o @ Object::Reference(_)) => contents.push(o.clone()),
            _ => {}
        }
        contents.push(Object::Reference(tail));
        let page = doc.get_dictionary_mut(page_id).map_err(other)?;
        page.set("Contents", contents);
        match res_ref {
            Some(r) => {
                doc.objects.insert(r, Object::Dictionary(res));
            }
            None => {
                doc.get_dictionary_mut(page_id).map_err(other)?.set("Resources", res);
            }
        }
    }
    p.step(overlays.len(), overlays.len() + 1)?;
    save(&mut doc, out)?;
    p.step(1, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    /// A PDF of `n` pages; page i says "page i" and the tree is two levels deep (pages inherit their size and resources).
    fn sample(n: u32) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let root_pages = doc.new_object_id();
        let mid = doc.new_object_id();
        let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let mut kids = Vec::new();
        for i in 1..=n {
            let c = doc.add_object(Stream::new(Dictionary::new(), format!("BT /F1 12 Tf 72 720 Td (page {i}) Tj ET").into_bytes()));
            kids.push(Object::Reference(doc.add_object(dictionary! { "Type" => "Page", "Parent" => mid, "Contents" => c })));
        }
        doc.objects.insert(mid, Object::Dictionary(dictionary! { "Type" => "Pages", "Parent" => root_pages, "Kids" => kids, "Count" => n as i64 }));
        doc.objects.insert(
            root_pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => vec![Object::Reference(mid)], "Count" => n as i64,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()], "Rotate" => 90,
                "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            }),
        );
        let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root_pages });
        doc.trailer.set("Root", cat);
        let mut buf = Vec::new();
        doc.save_to(&mut buf).unwrap();
        buf
    }

    fn texts(doc: &Document) -> Vec<String> {
        doc.get_pages().values().map(|&id| String::from_utf8_lossy(&doc.get_page_content(id).unwrap()).into_owned()).collect()
    }

    fn reread(mut doc: Document) -> Document {
        let mut buf = Vec::new();
        doc.save_modern(&mut buf).unwrap();
        Document::load_mem(&buf).unwrap()
    }

    #[test]
    fn pages_are_picked_reordered_turned_and_copied_from_several_files() {
        let a = open_mem(&sample(3), Path::new("a.pdf")).unwrap();
        let b = open_mem(&sample(2), Path::new("b.pdf")).unwrap();
        let picks = [
            (1, PagePick { page: 2, turns: 0 }),
            (0, PagePick { page: 3, turns: 1 }),
            (0, PagePick { page: 1, turns: -1 }),
            (0, PagePick { page: 1, turns: 0 }),
        ];
        let doc = reread(assemble(vec![a, b], &picks).unwrap());
        let t = texts(&doc);
        assert_eq!(t.len(), 4);
        assert!(t[0].contains("page 2") && t[1].contains("page 3") && t[2].contains("page 1") && t[3].contains("page 1"), "{t:?}");
        let rot: Vec<i64> = doc.get_pages().values().map(|&id| doc.get_dictionary(id).unwrap().get(b"Rotate").unwrap().as_i64().unwrap()).collect();
        assert_eq!(rot, vec![90, 180, 0, 90], "the inherited 90 plus the turns");
        for &id in doc.get_pages().values() {
            let page = doc.get_dictionary(id).unwrap();
            assert!(page.get(b"MediaBox").is_ok() && page.get(b"Resources").is_ok(), "inherited attributes are kept");
        }
    }

    #[test]
    fn a_merge_keeps_every_page_in_order_and_a_split_makes_a_file_a_range() {
        let dir = std::env::temp_dir().join(format!("rf-tools-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.pdf"), dir.join("b.pdf"));
        std::fs::write(&a, sample(2)).unwrap();
        std::fs::write(&b, sample(3)).unwrap();
        let cancel = AtomicBool::new(false);
        let p = Progress { report: &|_| {}, cancel: &cancel };
        let out = dir.join("m.pdf");
        merge(&[a.clone(), b.clone()], &out, &p).unwrap();
        let t = texts(&open(&out).unwrap());
        assert_eq!(t.len(), 5);
        assert!(t[1].contains("page 2") && t[2].contains("page 1") && t[4].contains("page 3"));
        let parts = split(&b, &[(1, 2), (3, 3)], &dir.join("parts"), &p).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(page_count(&parts[0]).unwrap(), 2);
        assert_eq!(page_count(&parts[1]).unwrap(), 1);
        let each = split(&b, &[], &dir.join("each"), &p).unwrap();
        assert_eq!(each.len(), 3);
        assert!(each[2].ends_with("b 003.pdf"));
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(matches!(merge(&[a, b], &dir.join("x.pdf"), &p), Err(ToolError::Cancelled)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pictures_become_pages_and_big_pictures_shrink() {
        let dir = std::env::temp_dir().join(format!("rf-tools-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::RgbImage::from_fn(1800, 1200, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8]));
        let (jpg, png) = (dir.join("a.jpg"), dir.join("b.png"));
        img.save(&jpg).unwrap();
        image::RgbaImage::from_pixel(100, 300, image::Rgba([255, 0, 0, 128])).save(&png).unwrap();
        assert_eq!(jpeg_components(&std::fs::read(&jpg).unwrap()), Some(3));
        let cancel = AtomicBool::new(false);
        let p = Progress { report: &|_| {}, cancel: &cancel };
        let out = dir.join("pics.pdf");
        images_to_pdf(&[jpg.clone(), png], Layout::default(), &out, &p).unwrap();
        let doc = open(&out).unwrap();
        let boxes: Vec<Vec<f32>> = doc
            .get_pages()
            .values()
            .map(|&id| doc.get_dictionary(id).unwrap().get(b"MediaBox").unwrap().as_array().unwrap().iter().map(|o| o.as_float().unwrap()).collect())
            .collect();
        assert!((boxes[0][2] - A4.1).abs() < 0.1, "a wide picture: landscape");
        assert!((boxes[1][2] - A4.0).abs() < 0.1, "a tall one: portrait");
        let small = dir.join("small.pdf");
        compress(&out, Level::High, &small, &p).unwrap();
        assert!(std::fs::metadata(&small).unwrap().len() < std::fs::metadata(&out).unwrap().len());
        assert_eq!(page_count(&small).unwrap(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_picture_fits_its_page_inside_the_margins() {
        let (page, (x, y, w, h)) = place(Layout { paper: Paper::A4, orientation: Orientation::Portrait, margin_mm: 10.0 }, 1000, 1000);
        assert_eq!(page, A4);
        let m = 10.0 * 72.0 / 25.4;
        assert!((w - (A4.0 - 2.0 * m)).abs() < 0.01 && (w - h).abs() < 0.01);
        assert!((x - m).abs() < 0.01 && (y - (A4.1 - h) / 2.0).abs() < 0.01);
        let (page, (x, _, w, _)) = place(Layout { paper: Paper::Fit, orientation: Orientation::Auto, margin_mm: 0.0 }, 800, 600);
        assert_eq!(page, (600.0, 450.0));
        assert_eq!((x, w), (0.0, 600.0));
    }

    #[test]
    fn a_drawing_lies_over_its_page_turned_back() {
        let dir = std::env::temp_dir().join(format!("rf-tools-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("s.pdf");
        std::fs::write(&src, sample(2)).unwrap();
        // the pages are turned 90: a drawing as shown is landscape (wide)
        let mut png = Vec::new();
        image::RgbaImage::from_fn(200, 100, |x, _| image::Rgba([255, 0, 0, if x < 20 { 255 } else { 0 }]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let cancel = AtomicBool::new(false);
        let p = Progress { report: &|_| {}, cancel: &cancel };
        let out = dir.join("o.pdf");
        stamp(&src, &[Overlay { page: 2, png }], &out, &p).unwrap();
        let doc = open(&out).unwrap();
        let ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
        let two = String::from_utf8_lossy(&doc.get_page_content(ids[1]).unwrap()).into_owned();
        assert!(two.starts_with("q") && two.contains("page 2") && two.contains("/IsletMk2 Do"), "{two}");
        assert!(!String::from_utf8_lossy(&doc.get_page_content(ids[0]).unwrap()).contains("IsletMk"));
        let (res, _) = doc.get_page_resources(ids[1]).unwrap();
        let xo = res.unwrap().get(b"XObject").unwrap().as_dict().unwrap();
        let img = doc.get_object(xo.get(b"IsletMk2").unwrap().as_reference().unwrap()).unwrap().as_stream().unwrap();
        assert_eq!((img.dict.get(b"Width").unwrap().as_i64().unwrap(), img.dict.get(b"Height").unwrap().as_i64().unwrap()), (100, 200), "turned back to the page's own way");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quarter_turns_wrap() {
        assert_eq!(rotation(0, 1), 90);
        assert_eq!(rotation(270, 1), 0);
        assert_eq!(rotation(0, -1), 270);
        assert_eq!(rotation(90, 6), 270);
    }
}
