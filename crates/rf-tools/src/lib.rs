//! Islet's office tools (Islet 1.0.8's Office/ToolsCatalog.cs, plus text from pictures): what there is, which files each one takes,
//! where its result goes, and the work itself. Everything runs on this PC; nothing is uploaded.
//!
//! - [`pdf`]: merge, split, arrange pages (order, turn, remove), compress, pictures to PDF (lopdf + image, pure Rust).
//! - [`render`]: a PDF's pages as pictures, through Windows' own PDF engine (Windows only).
//! - [`sheets`]: spreadsheets and CSV put together (calamine + rust_xlsxwriter, pure Rust).
//! - Office documents to PDF, PDF to Word, Word documents put together: Microsoft Office on this PC does it (`rf_win::office`).
//!
//! The work runs on a worker thread: [`run`] takes a [`Task`], reports how far it is, and stops early when asked.

pub mod images;
pub mod pdf;
#[cfg(windows)]
pub mod render;
pub mod sheets;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// A tool of the Tools window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    ViewPdf,
    ArrangePdf,
    MergePdf,
    SplitPdf,
    CompressPdf,
    ImagesToPdf,
    PdfToImages,
    /// Draw, write and sign on a PDF's pages.
    DrawPdf,
    ConvertImage,
    ShrinkImage,
    /// Text from pictures (Windows' recognizer).
    ImageText,
    /// Word, Excel and PowerPoint files as PDF (Office).
    OfficeToPdf,
    /// A PDF as a Word document (Word).
    PdfToWord,
    /// Word documents one after another (Word).
    MergeWord,
    /// Spreadsheets and CSV in one workbook.
    MergeSheets,
}

/// The groups the tools are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Pdf,
    Convert,
    Office,
    Image,
}

impl Tool {
    /// Every tool, in the order of the Tools window.
    pub const ALL: [Tool; 15] = [
        Tool::ViewPdf,
        Tool::ArrangePdf,
        Tool::DrawPdf,
        Tool::MergePdf,
        Tool::SplitPdf,
        Tool::CompressPdf,
        Tool::ImagesToPdf,
        Tool::PdfToImages,
        Tool::OfficeToPdf,
        Tool::PdfToWord,
        Tool::MergeWord,
        Tool::MergeSheets,
        Tool::ConvertImage,
        Tool::ShrinkImage,
        Tool::ImageText,
    ];

    pub fn group(self) -> Group {
        match self {
            Tool::ViewPdf | Tool::ArrangePdf | Tool::DrawPdf | Tool::MergePdf | Tool::SplitPdf | Tool::CompressPdf => Group::Pdf,
            Tool::ImagesToPdf | Tool::PdfToImages => Group::Convert,
            Tool::OfficeToPdf | Tool::PdfToWord | Tool::MergeWord | Tool::MergeSheets => Group::Office,
            Tool::ConvertImage | Tool::ShrinkImage | Tool::ImageText => Group::Image,
        }
    }

    /// The tool's id in a command line and in saved settings.
    pub fn id(self) -> &'static str {
        match self {
            Tool::ViewPdf => "view-pdf",
            Tool::ArrangePdf => "arrange-pdf",
            Tool::MergePdf => "merge-pdf",
            Tool::SplitPdf => "split-pdf",
            Tool::CompressPdf => "compress-pdf",
            Tool::ImagesToPdf => "images-to-pdf",
            Tool::PdfToImages => "pdf-to-images",
            Tool::DrawPdf => "draw-pdf",
            Tool::ConvertImage => "convert-image",
            Tool::ShrinkImage => "shrink-image",
            Tool::ImageText => "image-text",
            Tool::OfficeToPdf => "office-to-pdf",
            Tool::PdfToWord => "pdf-to-word",
            Tool::MergeWord => "merge-word",
            Tool::MergeSheets => "merge-sheets",
        }
    }

    pub fn from_id(id: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.id() == id)
    }

    /// Whether the tool takes these files (all of them; at least one, two for a merge).
    pub fn fits(self, files: &[PathBuf]) -> bool {
        let all = |kind: Kind| !files.is_empty() && files.iter().all(|f| kind_of(f) == Some(kind));
        match self {
            Tool::ViewPdf | Tool::ArrangePdf | Tool::SplitPdf | Tool::PdfToImages | Tool::DrawPdf => files.len() == 1 && all(Kind::Pdf),
            Tool::CompressPdf => all(Kind::Pdf),
            Tool::MergePdf => files.len() >= 2 && all(Kind::Pdf),
            Tool::ImagesToPdf | Tool::ConvertImage | Tool::ShrinkImage | Tool::ImageText => all(Kind::Image),
            Tool::OfficeToPdf => !files.is_empty() && files.iter().all(|f| matches!(kind_of(f), Some(Kind::Word | Kind::Sheet | Kind::Slides))),
            Tool::PdfToWord => all(Kind::Pdf),
            Tool::MergeWord => files.len() >= 2 && all(Kind::Word),
            Tool::MergeSheets => files.len() >= 2 && all(Kind::Sheet),
        }
    }

    /// The tools that take these files, in the window's order.
    pub fn for_files(files: &[PathBuf]) -> Vec<Tool> {
        Tool::ALL.into_iter().filter(|t| t.fits(files)).collect()
    }

    /// Which files the tool's "Choose files" dialog shows.
    pub fn accepts(self) -> Kind {
        match self {
            Tool::ImagesToPdf | Tool::ConvertImage | Tool::ShrinkImage | Tool::ImageText => Kind::Image,
            Tool::OfficeToPdf => Kind::Office,
            Tool::MergeWord => Kind::Word,
            Tool::MergeSheets => Kind::Sheet,
            _ => Kind::Pdf,
        }
    }

    /// Whether the tool takes more than one file.
    pub fn many(self) -> bool {
        matches!(
            self,
            Tool::MergePdf
                | Tool::CompressPdf
                | Tool::ImagesToPdf
                | Tool::ConvertImage
                | Tool::ShrinkImage
                | Tool::ImageText
                | Tool::OfficeToPdf
                | Tool::PdfToWord
                | Tool::MergeWord
                | Tool::MergeSheets
        )
    }

    /// Whether the tool takes this file (by its kind; how many files it needs aside).
    pub fn takes(self, file: &Path) -> bool {
        match (self.accepts(), kind_of(file)) {
            (Kind::Office, Some(k)) => matches!(k, Kind::Word | Kind::Sheet | Kind::Slides),
            (want, got) => got == Some(want),
        }
    }

    /// The Office programs the tool needs (none: it works without Office).
    pub fn needs_office(self) -> bool {
        matches!(self, Tool::OfficeToPdf | Tool::PdfToWord | Tool::MergeWord)
    }
}

/// What a file is, by its extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Image,
    /// Word documents.
    Word,
    /// Spreadsheets and CSV.
    Sheet,
    /// Presentations.
    Slides,
    /// Any of the three (only what a "Choose files" dialog shows; no file is of this kind).
    Office,
}

pub const WORD_EXTS: [&str; 6] = ["doc", "docx", "docm", "rtf", "odt", "dotx"];
pub const SHEET_EXTS: [&str; 7] = ["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv"];
pub const SLIDES_EXTS: [&str; 5] = ["ppt", "pptx", "pptm", "odp", "ppsx"];

/// The pictures a tool reads (the `image` crate's formats this build has).
/// (HEIC, HEIF and AVIF are read through Windows' own decoders.)
pub const IMAGE_EXTS: [&str; 11] = ["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "gif", "heic", "heif", "avif"];

pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext == "pdf" {
        Some(Kind::Pdf)
    } else if IMAGE_EXTS.contains(&ext.as_str()) {
        Some(Kind::Image)
    } else if WORD_EXTS.contains(&ext.as_str()) {
        Some(Kind::Word)
    } else if SHEET_EXTS.contains(&ext.as_str()) {
        Some(Kind::Sheet)
    } else if SLIDES_EXTS.contains(&ext.as_str()) {
        Some(Kind::Slides)
    } else {
        None
    }
}

/// Where a result goes: beside `input`, its name with ` (<note>)` added, never over a file that is there (then ` (<note> 2)`, ...).
pub fn output_path(input: &Path, note: &str, ext: &str) -> PathBuf {
    let dir = input.parent().unwrap_or(Path::new("."));
    let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    free_path(dir, &stem, note, ext, |p| p.exists())
}

/// The first of `<stem> (<note>).<ext>`, `<stem> (<note> 2).<ext>`... that `taken` says is free.
pub fn free_path(dir: &Path, stem: &str, note: &str, ext: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    for n in 1.. {
        let name = match (note.is_empty(), n) {
            (true, 1) => format!("{stem}.{ext}"),
            (true, n) => format!("{stem} ({n}).{ext}"),
            (false, 1) => format!("{stem} ({note}).{ext}"),
            (false, n) => format!("{stem} ({note} {n}).{ext}"),
        };
        let p = dir.join(name);
        if !taken(&p) {
            return p;
        }
    }
    unreachable!()
}

/// A folder for many results, as [`output_path`] names a file.
pub fn output_dir(input: &Path, note: &str) -> PathBuf {
    let dir = input.parent().unwrap_or(Path::new("."));
    let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    for n in 1.. {
        let p = if n == 1 { dir.join(format!("{stem} ({note})")) } else { dir.join(format!("{stem} ({note} {n})")) };
        if !p.exists() {
            return p;
        }
    }
    unreachable!()
}

/// Why a tool could not do its work.
#[derive(Debug)]
pub enum ToolError {
    /// The PDF needs a password (lopdf cannot open it; Windows' engine can, for pictures).
    Password(PathBuf),
    /// Not readable as what it should be.
    Unreadable(PathBuf, String),
    /// The user stopped it.
    Cancelled,
    /// Writing the result failed (a full disk, no permission...).
    Write(PathBuf, String),
    Other(String),
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolError::Password(p) => write!(f, "{} is protected with a password", p.display()),
            ToolError::Unreadable(p, why) => write!(f, "{} can't be read: {why}", p.display()),
            ToolError::Cancelled => f.write_str("stopped"),
            ToolError::Write(p, why) => write!(f, "{} can't be written: {why}", p.display()),
            ToolError::Other(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ToolError {}

/// The work to do, with its options.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// The pages of `files`, one after another, in this order.
    Merge { files: Vec<PathBuf>, note: String },
    /// One PDF a range (`ranges`), or one a page when `ranges` is empty.
    Split { file: PathBuf, ranges: Vec<(u32, u32)>, note: String },
    /// The PDF with its pages in this order, each turned by quarter turns (pages left out are removed).
    Arrange { file: PathBuf, pages: Vec<pdf::PagePick>, note: String },
    Compress { files: Vec<PathBuf>, level: pdf::Level, note: String },
    ImagesToPdf { files: Vec<PathBuf>, layout: pdf::Layout, note: String },
    /// Every page as a picture, `dpi` dots an inch.
    PdfToImages { file: PathBuf, format: ImageFormat, dpi: u32, note: String },
    /// The drawings laid over their pages.
    DrawPdf { file: PathBuf, overlays: Vec<pdf::Overlay>, note: String },
    ConvertImage { files: Vec<PathBuf>, to: images::Out, quality: u8 },
    ShrinkImage { files: Vec<PathBuf>, size: images::Size, quality: u8, note: String },
    /// The text of each picture into `<name> (<note>).txt`.
    ImageText { files: Vec<PathBuf>, note: String },
    /// Each file as `<name>.pdf` beside it.
    OfficeToPdf { files: Vec<PathBuf> },
    /// Each PDF as `<name>.docx` beside it.
    PdfToWord { files: Vec<PathBuf> },
    MergeWord { files: Vec<PathBuf>, page_breaks: bool, note: String },
    MergeSheets { files: Vec<PathBuf>, how: sheets::Merge, note: String },
}

/// A picture format to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpg,
}

impl ImageFormat {
    pub fn ext(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpg => "jpg",
        }
    }
}

/// How far the work is (0 to 1), and whether to stop.
pub struct Progress<'a> {
    pub report: &'a dyn Fn(f32),
    pub cancel: &'a AtomicBool,
}

impl Progress<'_> {
    pub fn step(&self, done: usize, of: usize) -> Result<(), ToolError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(ToolError::Cancelled);
        }
        (self.report)(if of == 0 { 1.0 } else { (done as f32 / of as f32).clamp(0.0, 1.0) });
        Ok(())
    }
}

/// Does the work. Blocks: a worker thread only. The result: the files (or the folder) made.
pub fn run(task: &Task, progress: &Progress) -> Result<Vec<PathBuf>, ToolError> {
    match task {
        Task::Merge { files, note } => {
            let first = files.first().ok_or_else(|| ToolError::Other("no files".into()))?;
            let out = output_path(first, note, "pdf");
            pdf::merge(files, &out, progress)?;
            Ok(vec![out])
        }
        Task::Split { file, ranges, note } => {
            let dir = output_dir(file, note);
            pdf::split(file, ranges, &dir, progress)
        }
        Task::Arrange { file, pages, note } => {
            let out = output_path(file, note, "pdf");
            pdf::arrange(file, pages, &out, progress)?;
            Ok(vec![out])
        }
        Task::Compress { files, level, note } => {
            let mut made = Vec::new();
            for (i, f) in files.iter().enumerate() {
                let out = output_path(f, note, "pdf");
                let sub = |x: f32| (progress.report)((i as f32 + x) / files.len() as f32);
                pdf::compress(f, *level, &out, &Progress { report: &sub, cancel: progress.cancel })?;
                made.push(out);
            }
            Ok(made)
        }
        Task::ImagesToPdf { files, layout, note } => {
            let first = files.first().ok_or_else(|| ToolError::Other("no files".into()))?;
            let out = output_path(first, note, "pdf");
            pdf::images_to_pdf(files, *layout, &out, progress)?;
            Ok(vec![out])
        }
        #[cfg(windows)]
        Task::PdfToImages { file, format, dpi, note } => {
            let dir = output_dir(file, note);
            render::pdf_to_images(file, *format, *dpi, &dir, progress)
        }
        #[cfg(not(windows))]
        Task::PdfToImages { .. } => Err(ToolError::Other("needs Windows".into())),
        Task::DrawPdf { file, overlays, note } => {
            let out = output_path(file, note, "pdf");
            pdf::stamp(file, overlays, &out, progress)?;
            Ok(vec![out])
        }
        Task::ConvertImage { files, to, quality } => images::convert(files, *to, *quality, progress),
        Task::ShrinkImage { files, size, quality, note } => images::shrink(files, *size, *quality, note, progress),
        #[cfg(windows)]
        Task::ImageText { files, note } => {
            let mut made = Vec::new();
            for (i, f) in files.iter().enumerate() {
                progress.step(i, files.len())?;
                let text = picture_text(f)?;
                let out = output_path(f, note, "txt");
                std::fs::write(&out, text.as_bytes()).map_err(|e| ToolError::Write(out.clone(), e.to_string()))?;
                made.push(out);
            }
            progress.step(1, 1)?;
            Ok(made)
        }
        #[cfg(not(windows))]
        Task::ImageText { .. } => Err(ToolError::Other("needs Windows".into())),
        #[cfg(windows)]
        Task::OfficeToPdf { files } => office::to_pdf(files, progress),
        #[cfg(windows)]
        Task::PdfToWord { files } => office::pdf_to_word(files, progress),
        #[cfg(windows)]
        Task::MergeWord { files, page_breaks, note } => {
            let first = files.first().ok_or_else(|| ToolError::Other("no files".into()))?;
            let out = output_path(first, note, "docx");
            office::merge_word(files, *page_breaks, &out, progress)?;
            Ok(vec![out])
        }
        #[cfg(not(windows))]
        Task::OfficeToPdf { .. } | Task::PdfToWord { .. } | Task::MergeWord { .. } => Err(ToolError::Other("needs Microsoft Office".into())),
        Task::MergeSheets { files, how, note } => {
            let first = files.first().ok_or_else(|| ToolError::Other("no files".into()))?;
            let out = output_path(first, note, "xlsx");
            sheets::merge(files, how, &out, progress)?;
            Ok(vec![out])
        }
    }
}

/// The Office work, one Office program started for all the files it opens.
#[cfg(windows)]
mod office {
    use std::path::{Path, PathBuf};

    use rf_win::office::{App, Session};

    use crate::{Kind, Progress, ToolError, kind_of, output_path};

    fn err(file: &Path, e: anyhow::Error) -> ToolError {
        let text = format!("{e:#}");
        if text.to_ascii_lowercase().contains("password") || text.contains("mật khẩu") {
            ToolError::Password(file.to_path_buf())
        } else {
            ToolError::Unreadable(file.to_path_buf(), text)
        }
    }

    fn start(app: App) -> Result<Session, ToolError> {
        Session::start(app).map_err(|e| ToolError::Other(format!("{e:#}")))
    }

    fn app_of(f: &Path) -> App {
        match kind_of(f) {
            Some(Kind::Sheet) => App::Excel,
            Some(Kind::Slides) => App::PowerPoint,
            _ => App::Word,
        }
    }

    pub fn to_pdf(files: &[PathBuf], p: &Progress) -> Result<Vec<PathBuf>, ToolError> {
        let mut made = Vec::new();
        // one program at a time, its files together, but the results in the order given
        let mut order: Vec<(usize, &PathBuf)> = files.iter().enumerate().collect();
        order.sort_by_key(|(_, f)| app_of(f) as u8);
        let mut outs: Vec<Option<PathBuf>> = vec![None; files.len()];
        let mut session: Option<Session> = None;
        for (done, (i, f)) in order.into_iter().enumerate() {
            p.step(done, files.len())?;
            let app = app_of(f);
            if session.as_ref().map(Session::app) != Some(app) {
                // the last program quits before the next one starts
                drop(session.take());
                session = Some(start(app)?);
            }
            let out = output_path(f, "", "pdf");
            session.as_ref().unwrap().to_pdf(f, &out).map_err(|e| err(f, e))?;
            outs[i] = Some(out);
        }
        drop(session);
        made.extend(outs.into_iter().flatten());
        p.step(1, 1)?;
        Ok(made)
    }

    pub fn pdf_to_word(files: &[PathBuf], p: &Progress) -> Result<Vec<PathBuf>, ToolError> {
        let word = start(App::Word)?;
        let mut made = Vec::new();
        for (i, f) in files.iter().enumerate() {
            p.step(i, files.len())?;
            let out = output_path(f, "", "docx");
            word.pdf_to_word(f, &out).map_err(|e| err(f, e))?;
            made.push(out);
        }
        p.step(1, 1)?;
        Ok(made)
    }

    pub fn merge_word(files: &[PathBuf], page_breaks: bool, out: &Path, p: &Progress) -> Result<(), ToolError> {
        let word = start(App::Word)?;
        let mut stopped = false;
        let done = word.merge_word(files, page_breaks, out, &mut |i| {
            stopped = p.step(i, files.len()).is_err();
            !stopped
        });
        if stopped {
            let _ = std::fs::remove_file(out);
            return Err(ToolError::Cancelled);
        }
        done.map_err(|e| ToolError::Other(format!("{e:#}")))?;
        p.step(1, 1)
    }
}

/// The text in a picture (Windows' recognizer; Vietnamese when Windows has its language pack).
#[cfg(windows)]
pub fn picture_text(path: &Path) -> Result<String, ToolError> {
    let img = images::load(path)?.to_rgba8();
    let (width, height) = img.dimensions();
    let mut data = img.into_raw();
    for px in data.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    rf_win::ocr::recognize_text(&rf_win::thumbs::Bgra { width, height, data }).map_err(|e| ToolError::Other(format!("{e:#}")))
}

/// Reads page ranges as people write them: "1-3, 5, 8-" (an open end is the last page). Pages count from 1; `None` for text that
/// does not read or a page past `pages`.
pub fn parse_ranges(text: &str, pages: u32) -> Option<Vec<(u32, u32)>> {
    let mut out = Vec::new();
    for part in text.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => {
                let a: u32 = if a.trim().is_empty() { 1 } else { a.trim().parse().ok()? };
                let b: u32 = if b.trim().is_empty() { pages } else { b.trim().parse().ok()? };
                (a, b)
            }
            None => {
                let n: u32 = part.parse().ok()?;
                (n, n)
            }
        };
        if a == 0 || b < a || b > pages {
            return None;
        }
        out.push((a, b));
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pb(v: &[&str]) -> Vec<PathBuf> {
        v.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn tools_take_the_files_they_are_for() {
        assert_eq!(
            Tool::for_files(&pb(&["a.pdf"])),
            vec![Tool::ViewPdf, Tool::ArrangePdf, Tool::DrawPdf, Tool::SplitPdf, Tool::CompressPdf, Tool::PdfToImages, Tool::PdfToWord]
        );
        assert_eq!(Tool::for_files(&pb(&["a.pdf", "b.PDF"])), vec![Tool::MergePdf, Tool::CompressPdf, Tool::PdfToWord]);
        assert_eq!(Tool::for_files(&pb(&["a.docx", "b.doc"])), vec![Tool::OfficeToPdf, Tool::MergeWord]);
        assert_eq!(Tool::for_files(&pb(&["a.xlsx", "b.csv"])), vec![Tool::OfficeToPdf, Tool::MergeSheets]);
        assert_eq!(Tool::for_files(&pb(&["a.pptx", "b.xlsx", "c.docx"])), vec![Tool::OfficeToPdf]);
        assert_eq!(Tool::for_files(&pb(&["a.jpg", "b.png"])), vec![Tool::ImagesToPdf, Tool::ConvertImage, Tool::ShrinkImage, Tool::ImageText]);
        assert!(Tool::for_files(&pb(&["a.pdf", "b.png"])).is_empty());
        assert_eq!(Tool::for_files(&pb(&["a.docx"])), vec![Tool::OfficeToPdf]);
        assert!(Tool::for_files(&pb(&["a.zip"])).is_empty());
        assert!(Tool::for_files(&[]).is_empty());
        for t in Tool::ALL {
            assert_eq!(Tool::from_id(t.id()), Some(t));
        }
    }

    #[test]
    fn results_never_take_the_place_of_a_file() {
        let taken = |p: &Path| p.ends_with("a (merged).pdf") || p.ends_with("a (merged 2).pdf");
        assert_eq!(free_path(Path::new("d"), "a", "merged", "pdf", taken), Path::new("d").join("a (merged 3).pdf"));
        assert_eq!(free_path(Path::new("d"), "a", "merged", "pdf", |_| false), Path::new("d").join("a (merged).pdf"));
        assert_eq!(free_path(Path::new("d"), "a", "", "png", |p: &Path| p.ends_with("a.png")), Path::new("d").join("a (2).png"));
    }

    #[test]
    fn ranges_read_as_people_write_them() {
        assert_eq!(parse_ranges("1-3, 5, 8-", 10), Some(vec![(1, 3), (5, 5), (8, 10)]));
        assert_eq!(parse_ranges("-2", 4), Some(vec![(1, 2)]));
        assert_eq!(parse_ranges("", 4), None);
        assert_eq!(parse_ranges("0", 4), None);
        assert_eq!(parse_ranges("3-2", 4), None);
        assert_eq!(parse_ranges("5", 4), None);
        assert_eq!(parse_ranges("a", 4), None);
    }
}
