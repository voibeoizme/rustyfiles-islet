//! The Tools window (Islet's ToolsHost): the office tools of `rf_tools`. At the left the tools by group and the jobs; at the right the
//! tools' grid with a place to drop files, or the open tool: its files, its options, and Run. A job runs on a worker thread; the window
//! shows how far it is, and when it ends the island says so (Open, Show, Send). Results go beside the files, never over them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_tools::pdf::{Layout, Level, Orientation, PagePick, Paper};
use rf_tools::{Group, ImageFormat, Task, Tool};

use super::island::Island;
use crate::t;
use crate::ui::theme::{self, WindowPalette as Palette};

/// The tool's name.
pub fn name(tool: Tool) -> &'static str {
    match tool {
        Tool::ViewPdf => t!("View PDF"),
        Tool::ArrangePdf => t!("Arrange pages"),
        Tool::MergePdf => t!("Merge PDF"),
        Tool::SplitPdf => t!("Split PDF"),
        Tool::CompressPdf => t!("Compress PDF"),
        Tool::ImagesToPdf => t!("Pictures to PDF"),
        Tool::PdfToImages => t!("PDF to pictures"),
        Tool::DrawPdf => t!("Draw and sign"),
        Tool::ConvertImage => t!("Change picture format"),
        Tool::ShrinkImage => t!("Shrink pictures"),
        Tool::ImageText => t!("Get text from pictures"),
        Tool::OfficeToPdf => t!("Word, Excel, PowerPoint to PDF"),
        Tool::PdfToWord => t!("PDF to Word"),
        Tool::MergeWord => t!("Merge Word documents"),
        Tool::MergeSheets => t!("Merge spreadsheets"),
    }
}

fn about(tool: Tool) -> &'static str {
    match tool {
        Tool::ViewPdf => t!("Read a PDF page by page."),
        Tool::ArrangePdf => t!("Change the order of the pages, turn them, take some out."),
        Tool::MergePdf => t!("Two or more PDFs into one, in the order you set."),
        Tool::SplitPdf => t!("One PDF a page, or one a range of pages."),
        Tool::CompressPdf => t!("Smaller pictures inside, a smaller file. A PDF of text hardly shrinks."),
        Tool::ImagesToPdf => t!("JPG, PNG, WebP... one picture a page, on A4 or as big as the picture."),
        Tool::PdfToImages => t!("Every page as a PNG or JPG picture."),
        Tool::DrawPdf => t!("Draw, write, highlight or sign on the pages of a PDF."),
        Tool::ConvertImage => t!("JPG, PNG, WebP, BMP, TIFF; reads HEIC from an iPhone too."),
        Tool::ShrinkImage => t!("Smaller pictures: fewer pixels, a lower JPEG quality."),
        Tool::ImageText => t!("The text in a picture or a screenshot, to copy. Windows reads it on this PC."),
        Tool::OfficeToPdf => t!("Documents, workbooks and presentations as PDF, made by Office on this PC."),
        Tool::PdfToWord => t!("A PDF as a Word document you can edit. Word rebuilds the text, tables and pictures."),
        Tool::MergeWord => t!("Two or more Word documents into one, each from a new page if you like."),
        Tool::MergeSheets => t!("Excel and CSV files in one workbook: rows under each other by column name, or a sheet each."),
    }
}

pub(super) fn icon(tool: Tool) -> L {
    match tool {
        Tool::ViewPdf => L::BookOpen,
        Tool::ArrangePdf => L::LayoutGrid,
        Tool::MergePdf => L::Combine,
        Tool::SplitPdf => L::Scissors,
        Tool::CompressPdf => L::Minimize2,
        Tool::ImagesToPdf => L::FileImage,
        Tool::PdfToImages => L::Image,
        Tool::DrawPdf => L::Signature,
        Tool::ConvertImage => L::RefreshCw,
        Tool::ShrinkImage => L::Shrink,
        Tool::ImageText => L::ScanText,
        Tool::OfficeToPdf => L::FileOutput,
        Tool::PdfToWord => L::FileText,
        Tool::MergeWord => L::Files,
        Tool::MergeSheets => L::Sheet,
    }
}

/// What a result is called beside its file: "Report (merged).pdf".
fn note(tool: Tool) -> String {
    match tool {
        Tool::MergePdf => t!("merged"),
        Tool::SplitPdf => t!("split"),
        Tool::ArrangePdf => t!("arranged"),
        Tool::CompressPdf => t!("compressed"),
        Tool::ImagesToPdf => t!("PDF"),
        Tool::PdfToImages => t!("pictures"),
        Tool::DrawPdf => t!("signed"),
        Tool::ShrinkImage => t!("smaller"),
        Tool::ImageText => t!("text"),
        Tool::MergeWord | Tool::MergeSheets => t!("merged"),
        Tool::ViewPdf | Tool::ConvertImage | Tool::OfficeToPdf | Tool::PdfToWord => "",
    }
    .to_string()
}

fn group_name(g: Group) -> &'static str {
    match g {
        Group::Pdf => t!("PDF"),
        Group::Convert => t!("Convert"),
        Group::Office => t!("Word and Excel"),
        Group::Image => t!("Pictures"),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum JobState {
    Running,
    Done(Vec<PathBuf>),
    Failed(String),
    Cancelled,
}

struct Job {
    id: u64,
    tool: Tool,
    what: String,
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    state: JobState,
}

impl Job {
    fn fraction(&self) -> f32 {
        f32::from_bits(self.progress.load(Ordering::Relaxed))
    }
}

/// A page drawn small (arranging) or big (viewing).
type Pages = HashMap<u32, Arc<RenderImage>>;

pub struct ToolsWindow {
    /// The island, when it opened this (a job's end is told on it); the Tools page of the main window has none.
    island: Option<WeakEntity<Island>>,
    tool: Option<Tool>,
    files: Vec<PathBuf>,
    level: Level,
    layout: Layout,
    format: ImageFormat,
    dpi: u32,
    /// Split: one file a page (else by `ranges`).
    each_page: bool,
    ranges: String,
    /// Arrange: the pages of the result, in order.
    picks: Vec<PagePick>,
    page_count: u32,
    pages: Pages,
    /// The pages as drawn, to turn them (arranging), and the turned ones by (page, quarter turns).
    raw: HashMap<u32, rf_win::thumbs::Bgra>,
    turned: HashMap<(u32, i32), Arc<RenderImage>>,
    /// The file and width the pages were drawn for (a new file or tool draws them again).
    pages_for: Option<(PathBuf, u32)>,
    pages_gen: u64,
    img_out: rf_tools::images::Out,
    img_quality: u8,
    img_size: rf_tools::images::Size,
    /// Draw and sign: the marks of each page (from 1), with the picture of the page they were drawn on and its size.
    drawn: HashMap<u32, (Vec<rf_win::annotate::Mark>, (u32, u32))>,
    /// Whether Windows reads Vietnamese (asked once, off the UI thread).
    reads_vi: Option<bool>,
    jobs: Vec<Job>,
    next_job: u64,
    /// A line under the options: why Run cannot go, or what went wrong.
    said: Option<String>,
    ticking: bool,
    /// Which Office programs are installed: Word, Excel, PowerPoint.
    office: [bool; 3],
    /// Merge Word: each document from a new page.
    page_breaks: bool,
    /// Merge spreadsheets: rows under each other (else a sheet each), and a first column naming the file.
    sheets_append: bool,
    sheets_source: bool,
}

const GROUPS: [Group; 4] = [Group::Pdf, Group::Convert, Group::Office, Group::Image];

/// What the island (or a start with `--tools`) asked the Tools page to open: a tool, the files. The page takes it when it is drawn.
static PENDING: std::sync::Mutex<Option<(Option<Tool>, Vec<PathBuf>)>> = std::sync::Mutex::new(None);

/// Asks the Tools page to open `tool` with `files` (the page shows it at its next frame: the workspace brings the page up).
pub fn request(tool: Option<Tool>, files: Vec<PathBuf>) {
    *PENDING.lock().unwrap_or_else(|p| p.into_inner()) = Some((tool, files));
}

/// What was asked for and not yet shown.
pub fn take_request() -> Option<(Option<Tool>, Vec<PathBuf>)> {
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).take()
}

/// The start argument and the message a running rustyfiles gets: `--tools=<tool's number in Tool::ALL, or nothing>`, the files after
/// it (each an argument of its own; in the message, tab-separated).
pub const ARG: &str = "--tools=";

/// The message for a running rustyfiles: the argument, then the files, all on ONE line, tabs apart (a path has no tab). The pipe that
/// carries it to the running window reads a message a line (`rf_win::single_instance`): with a file a line, each file came as a
/// launch of its own and the window tried to open it as a folder ("not available"), while the page opened with no file.
pub fn message(tool: Option<Tool>, files: &[PathBuf]) -> String {
    let n = tool.and_then(|t| Tool::ALL.iter().position(|x| *x == t)).map_or(String::new(), |i| i.to_string());
    std::iter::once(format!("{ARG}{n}")).chain(files.iter().map(|f| f.to_string_lossy().into_owned())).collect::<Vec<_>>().join("\t")
}

/// The message read back: the tool and the files (`None`: not a Tools message).
pub fn parse_message(msg: &str) -> Option<(Option<Tool>, Vec<PathBuf>)> {
    let mut parts = msg.trim_end_matches(['\r', '\n']).split('\t');
    let n = parts.next()?.trim().strip_prefix(ARG)?;
    let tool = n.parse::<usize>().ok().and_then(|i| Tool::ALL.get(i).copied());
    Some((tool, parts.map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect()))
}

impl ToolsWindow {
    /// The Tools page of the main window (`Location::Tools`): every tool in a list at the left, the one chosen at the right.
    pub fn page(cx: &mut Context<Self>) -> ToolsWindow {
        let mut w = ToolsWindow {
            island: None,
            tool: None,
            files: Vec::new(),
            level: Level::Medium,
            layout: Layout::default(),
            format: ImageFormat::Png,
            dpi: 150,
            each_page: true,
            ranges: String::new(),
            picks: Vec::new(),
            page_count: 0,
            pages: Pages::new(),
            raw: HashMap::new(),
            turned: HashMap::new(),
            pages_for: None,
            pages_gen: 0,
            img_out: rf_tools::images::Out::Jpg,
            img_quality: 85,
            img_size: rf_tools::images::Size::Percent(50),
            drawn: HashMap::new(),
            reads_vi: None,
            jobs: Vec::new(),
            next_job: 1,
            said: None,
            ticking: false,
            office: [
                rf_win::office::installed(rf_win::office::App::Word),
                rf_win::office::installed(rf_win::office::App::Excel),
                rf_win::office::installed(rf_win::office::App::PowerPoint),
            ],
            page_breaks: true,
            sheets_append: true,
            sheets_source: true,
        };
        if let Some((tool, files)) = take_request() {
            w.open_with(tool, files, cx);
        }
        w
    }

    /// Opens `tool` with `files` (a tool that does not take them opens the list with them; one tool that fits opens itself).
    pub(crate) fn open_with(&mut self, tool: Option<Tool>, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        let tool = tool.or_else(|| {
            let fits = Tool::for_files(&files);
            (fits.len() == 1).then(|| fits[0])
        });
        if !files.is_empty() || tool.is_some() {
            self.show(tool, files, cx);
        }
    }
}

impl ToolsWindow {
    fn show(&mut self, tool: Option<Tool>, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.tool = tool;
        self.said = None;
        self.files = match tool {
            Some(t) => files.into_iter().filter(|f| t.takes(f)).collect(),
            None => files,
        };
        if let Some(t) = tool
            && !t.many()
        {
            self.files.truncate(1);
        }
        self.load_pages(cx);
        cx.notify();
    }

    /// The files added by a drop or the dialog: to the open tool, or to the grid (which then shows the tools that take them).
    fn add(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        match self.tool {
            Some(t) if t.many() => {
                let mut all = self.files.clone();
                for f in files {
                    if !all.contains(&f) {
                        all.push(f);
                    }
                }
                self.show(Some(t), all, cx);
            }
            Some(t) => self.show(Some(t), files, cx),
            None => {
                let fits = Tool::for_files(&files);
                if fits.len() == 1 {
                    self.show(Some(fits[0]), files, cx);
                } else {
                    self.files = files;
                    self.said = fits.is_empty().then(|| t!("No tool takes these files.").to_string());
                    cx.notify();
                }
            }
        }
    }

    fn choose_files(&mut self, cx: &mut Context<Self>) {
        let kind = self.tool.map(Tool::accepts);
        let many = self.tool.is_none_or(Tool::many);
        let (send, receive) = futures::channel::oneshot::channel();
        let title = t!("Choose files");
        let (label, pattern) = match kind {
            Some(rf_tools::Kind::Pdf) => (t!("PDF files"), "*.pdf"),
            Some(rf_tools::Kind::Image) => (t!("Pictures"), "*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.tif;*.tiff;*.gif;*.heic;*.heif;*.avif"),
            Some(rf_tools::Kind::Word) => (t!("Word documents"), "*.doc;*.docx;*.docm;*.rtf;*.odt;*.dotx"),
            Some(rf_tools::Kind::Sheet) => (t!("Spreadsheets"), "*.xlsx;*.xlsm;*.xlsb;*.xls;*.ods;*.csv;*.tsv"),
            Some(rf_tools::Kind::Slides) => (t!("Presentations"), "*.ppt;*.pptx;*.pptm;*.odp;*.ppsx"),
            Some(rf_tools::Kind::Office) => (
                t!("Office files"),
                "*.doc;*.docx;*.docm;*.rtf;*.odt;*.dotx;*.xlsx;*.xlsm;*.xlsb;*.xls;*.ods;*.csv;*.tsv;*.ppt;*.pptx;*.pptm;*.odp;*.ppsx",
            ),
            None => (
                t!("PDF, pictures and Office files"),
                "*.pdf;*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.tif;*.tiff;*.gif;*.heic;*.heif;*.avif;*.doc;*.docx;*.rtf;*.odt;*.xlsx;*.xlsm;*.xls;*.ods;*.csv;*.ppt;*.pptx;*.odp",
            ),
        };
        rf_win::sta::run(move |owner| {
            let got = if many {
                rf_win::dialogs::pick_many(owner, title, &[(label, pattern)])
            } else {
                rf_win::dialogs::pick(owner, title, rf_win::dialogs::Pick::File { filters: &[(label, pattern)] }).into_iter().collect()
            };
            let _ = send.send(got);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(files) = receive.await
                && !files.is_empty()
            {
                let _ = this.update(cx, |w, cx| w.add(files, cx));
            }
        })
        .detach();
    }

    /// Draws the pages of the open PDF for viewing or arranging (on a worker thread, page by page).
    fn load_pages(&mut self, cx: &mut Context<Self>) {
        if self.tool == Some(Tool::ImageText) && self.reads_vi.is_none() {
            self.reads_vi = Some(true);
            cx.spawn(async move |this, cx| {
                let vi = cx.background_executor().spawn(async { rf_win::ocr::reads_vietnamese() }).await;
                let _ = this.update(cx, |w, cx| {
                    w.reads_vi = Some(vi);
                    cx.notify();
                });
            })
            .detach();
        }
        let width = match self.tool {
            Some(Tool::ViewPdf) => 900,
            Some(Tool::ArrangePdf | Tool::DrawPdf) => 220,
            _ => return,
        };
        let Some(file) = self.files.first().cloned() else { return };
        if self.pages_for.as_ref() == Some(&(file.clone(), width)) {
            return;
        }
        self.pages_for = Some((file.clone(), width));
        self.pages.clear();
        self.drawn.clear();
        self.raw.clear();
        self.turned.clear();
        self.picks.clear();
        self.page_count = 0;
        self.pages_gen += 1;
        let generation = self.pages_gen;
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Result<(u32, u32, Option<rf_win::thumbs::Bgra>), String>>();
        std::thread::spawn(move || {
            let pdf = match rf_tools::render::open(&file, None) {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.unbounded_send(Err(match e {
                        rf_tools::ToolError::Password(_) => t!("This PDF is protected with a password.").to_string(),
                        other => other.to_string(),
                    }));
                    return;
                }
            };
            let n = pdf.page_count().min(500);
            for i in 0..n {
                let page = pdf.render(i, width).ok();
                if tx.unbounded_send(Ok((n, i + 1, page))).is_err() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            use futures::StreamExt;
            while let Some(msg) = rx.next().await {
                let alive = this.update(cx, |w, cx| {
                    if w.pages_gen != generation {
                        return false;
                    }
                    match msg {
                        Ok((n, page, bgra)) => {
                            if w.page_count != n {
                                w.page_count = n;
                                w.picks = (1..=n).map(|page| PagePick { page, turns: 0 }).collect();
                            }
                            if let Some(bgra) = bgra {
                                if w.tool == Some(Tool::ArrangePdf) {
                                    w.raw.insert(page, bgra.clone());
                                }
                                if let Some(img) = crate::ui::icons::to_image(bgra) {
                                    w.pages.insert(page, img);
                                }
                            }
                        }
                        Err(e) => w.said = Some(e),
                    }
                    cx.notify();
                    true
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// The task the open tool would run now, or why it cannot.
    fn task(&self) -> Result<Task, String> {
        let tool = self.tool.ok_or_default()?;
        let need = |ok: bool, why: &str| if ok { Ok(()) } else { Err(why.to_string()) };
        let note = note(tool);
        match tool {
            Tool::ViewPdf => Err(String::new()),
            Tool::MergePdf => {
                need(self.files.len() >= 2, t!("Add two PDFs or more."))?;
                Ok(Task::Merge { files: self.files.clone(), note })
            }
            Tool::CompressPdf => {
                need(!self.files.is_empty(), t!("Add a PDF."))?;
                Ok(Task::Compress { files: self.files.clone(), level: self.level, note })
            }
            Tool::ImagesToPdf => {
                need(!self.files.is_empty(), t!("Add pictures."))?;
                Ok(Task::ImagesToPdf { files: self.files.clone(), layout: self.layout, note })
            }
            Tool::SplitPdf => {
                let file = self.files.first().cloned().ok_or_else(|| t!("Add a PDF.").to_string())?;
                let ranges = if self.each_page {
                    Vec::new()
                } else {
                    let n = rf_tools::pdf::page_count(&file).map_err(|e| e.to_string())?;
                    rf_tools::parse_ranges(&self.ranges, n).ok_or_else(|| format!("{} (1-{n})", t!("Write the pages as 1-3, 5, 8-")))?
                };
                Ok(Task::Split { file, ranges, note })
            }
            Tool::ArrangePdf => {
                let file = self.files.first().cloned().ok_or_else(|| t!("Add a PDF.").to_string())?;
                need(!self.picks.is_empty(), t!("Keep one page at least."))?;
                Ok(Task::Arrange { file, pages: self.picks.clone(), note })
            }
            Tool::PdfToImages => {
                let file = self.files.first().cloned().ok_or_else(|| t!("Add a PDF.").to_string())?;
                Ok(Task::PdfToImages { file, format: self.format, dpi: self.dpi, note })
            }
            Tool::DrawPdf => {
                let file = self.files.first().cloned().ok_or_else(|| t!("Add a PDF.").to_string())?;
                need(self.drawn.values().any(|(m, _)| !m.is_empty()), t!("Draw on a page first."))?;
                Ok(Task::DrawPdf { file, overlays: Vec::new(), note })
            }
            Tool::ConvertImage => {
                need(!self.files.is_empty(), t!("Add pictures."))?;
                Ok(Task::ConvertImage { files: self.files.clone(), to: self.img_out, quality: self.img_quality })
            }
            Tool::ShrinkImage => {
                need(!self.files.is_empty(), t!("Add pictures."))?;
                Ok(Task::ShrinkImage { files: self.files.clone(), size: self.img_size, quality: self.img_quality, note })
            }
            Tool::ImageText => {
                need(!self.files.is_empty(), t!("Add pictures."))?;
                Ok(Task::ImageText { files: self.files.clone(), note })
            }
            Tool::OfficeToPdf => {
                need(!self.files.is_empty(), t!("Add Word, Excel or PowerPoint files."))?;
                if let Some(why) = self.missing_office(tool) {
                    return Err(why.to_string());
                }
                Ok(Task::OfficeToPdf { files: self.files.clone() })
            }
            Tool::PdfToWord => {
                need(!self.files.is_empty(), t!("Add a PDF."))?;
                need(self.office[0], t!("This needs Microsoft Word on this PC."))?;
                Ok(Task::PdfToWord { files: self.files.clone() })
            }
            Tool::MergeWord => {
                need(self.files.len() >= 2, t!("Add two Word documents at least."))?;
                need(self.office[0], t!("This needs Microsoft Word on this PC."))?;
                Ok(Task::MergeWord { files: self.files.clone(), page_breaks: self.page_breaks, note })
            }
            Tool::MergeSheets => {
                need(self.files.len() >= 2, t!("Add two spreadsheets at least."))?;
                let how = if self.sheets_append {
                    rf_tools::sheets::Merge::Append { source: self.sheets_source.then(|| t!("From file").to_string()) }
                } else {
                    rf_tools::sheets::Merge::Sheets
                };
                Ok(Task::MergeSheets { files: self.files.clone(), how, note })
            }
        }
    }

    /// Why an Office tool cannot run here (the program it needs is not installed), for these files when there are some.
    fn missing_office(&self, tool: Tool) -> Option<&'static str> {
        match tool {
            Tool::PdfToWord | Tool::MergeWord => (!self.office[0]).then(|| t!("This needs Microsoft Word on this PC.")),
            Tool::OfficeToPdf => {
                if !self.office.iter().any(|x| *x) {
                    return Some(t!("This needs Microsoft Office on this PC."));
                }
                self.files.iter().find_map(|f| match rf_tools::kind_of(f) {
                    Some(rf_tools::Kind::Word) if !self.office[0] => Some(t!("Word files need Microsoft Word on this PC.")),
                    Some(rf_tools::Kind::Sheet) if !self.office[1] => Some(t!("Excel files need Microsoft Excel on this PC.")),
                    Some(rf_tools::Kind::Slides) if !self.office[2] => Some(t!("PowerPoint files need Microsoft PowerPoint on this PC.")),
                    _ => None,
                })
            }
            _ => None,
        }
    }

    fn run(&mut self, cx: &mut Context<Self>) {
        let task = match self.task() {
            Ok(t) => t,
            Err(why) => {
                self.said = (!why.is_empty()).then_some(why);
                cx.notify();
                return;
            }
        };
        let Some(tool) = self.tool else { return };
        let progress = Arc::new(AtomicU32::new(0f32.to_bits()));
        let cancel = Arc::new(AtomicBool::new(false));
        let id = self.next_job;
        self.next_job += 1;
        let what = match self.files.as_slice() {
            [one] => one.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            many => format!("{} {}", many.len(), t!("files")),
        };
        self.jobs.insert(0, Job { id, tool, what, progress: progress.clone(), cancel: cancel.clone(), state: JobState::Running });
        self.jobs.truncate(12);
        self.said = None;
        let (send, receive) = futures::channel::oneshot::channel();
        let drawn: Vec<(u32, Vec<rf_win::annotate::Mark>, (u32, u32))> = self.drawn.iter().filter(|(_, (m, _))| !m.is_empty()).map(|(p, (m, s))| (*p, m.clone(), *s)).collect();
        let mut task = task;
        std::thread::spawn(move || {
            if let Task::DrawPdf { overlays, .. } = &mut task {
                // each page's marks on a clear picture of the page's size
                for (page, marks, (w, h)) in drawn {
                    let mut clear = Vec::new();
                    let _ = image::RgbaImage::new(w, h).write_to(&mut std::io::Cursor::new(&mut clear), image::ImageFormat::Png);
                    match rf_win::annotate::render(&clear, &marks) {
                        Ok(png) => overlays.push(rf_tools::pdf::Overlay { page, png }),
                        Err(e) => log::warn!("islet: the drawing of page {page} could not be made: {e}"),
                    }
                }
            }
            let report = |f: f32| progress.store(f.to_bits(), Ordering::Relaxed);
            let r = rf_tools::run(&task, &rf_tools::Progress { report: &report, cancel: &cancel });
            let _ = send.send(r);
        });
        cx.spawn(async move |this, cx| {
            let r = receive.await.unwrap_or_else(|_| Err(rf_tools::ToolError::Other("stopped".into())));
            let _ = this.update(cx, |w, cx| w.finished(id, r, cx));
        })
        .detach();
        self.tick(cx);
        cx.notify();
    }

    /// Redraws while a job runs (its bar).
    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                let more = this.update(cx, |w, cx| {
                    cx.notify();
                    let more = w.jobs.iter().any(|j| j.state == JobState::Running);
                    w.ticking = more;
                    more
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn finished(&mut self, id: u64, r: Result<Vec<PathBuf>, rf_tools::ToolError>, cx: &mut Context<Self>) {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else { return };
        job.state = match r {
            Ok(files) => JobState::Done(files),
            Err(rf_tools::ToolError::Cancelled) => JobState::Cancelled,
            Err(rf_tools::ToolError::Password(p)) => JobState::Failed(format!("{}: {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), t!("protected with a password"))),
            Err(e) => JobState::Failed(e.to_string()),
        };
        if job.tool == Tool::ImageText
            && let JobState::Done(files) = &job.state
        {
            // the text goes to the clipboard too
            let text: Vec<String> = files.iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect();
            let text = text.join("\n\n");
            if !text.trim().is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.said = Some(t!("The text is copied.").to_string());
            }
        }
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else { return };
        let title = name(job.tool).to_string();
        let result = match &job.state {
            JobState::Done(files) => Some(Ok(files.clone())),
            JobState::Failed(e) => Some(Err(e.clone())),
            _ => None,
        };
        if let Some(result) = result {
            match &self.island {
                Some(island) => {
                    let _ = island.update(cx, |me, cx| me.tool_done(title, result, cx));
                }
                // the page in the main rustyfiles: the island is another process, told on its pipe (off this thread: the pipe may wait)
                None => {
                    std::thread::spawn(move || {
                        if !crate::pipe::send_tool_done(&title, &result) {
                            log::debug!("tools: no island to tell that {title} ended");
                        }
                    });
                }
            }
        }
        cx.notify();
    }
}

impl ToolsWindow {
    /// Turns page `i` of the result by `by` quarter turns (and makes its turned picture).
    fn turn(&mut self, i: usize, by: i32) {
        let Some(pick) = self.picks.get_mut(i) else { return };
        pick.turns = (pick.turns + by).rem_euclid(4);
        let (page, q) = (pick.page, pick.turns);
        if q == 0 || self.turned.contains_key(&(page, q)) {
            return;
        }
        let Some(b) = self.raw.get(&page) else { return };
        let Some(img) = image::RgbaImage::from_raw(b.width, b.height, b.data.clone()) else { return };
        let r = match q {
            1 => image::imageops::rotate90(&img),
            2 => image::imageops::rotate180(&img),
            _ => image::imageops::rotate270(&img),
        };
        let (width, height) = r.dimensions();
        if let Some(t) = crate::ui::icons::to_image(rf_win::thumbs::Bgra { width, height, data: r.into_raw() }) {
            self.turned.insert((page, q), t);
        }
    }
}

/// `Option::ok_or` with an empty reason (no tool open: nothing to run).
trait OkOrDefault<T> {
    fn ok_or_default(self) -> Result<T, String>;
}

impl<T> OkOrDefault<T> for Option<T> {
    fn ok_or_default(self) -> Result<T, String> {
        self.ok_or_else(String::new)
    }
}

/// A button with words (`main`: the accent).
fn action(id: impl Into<ElementId>, p: &Palette, icon: Option<L>, label: String, main: bool, on: impl Fn(&mut ToolsWindow, &mut Context<ToolsWindow>) + 'static, cx: &mut Context<ToolsWindow>) -> Stateful<Div> {
    h_flex()
        .id(id)
        .h(px(32.))
        .px(px(14.))
        .gap(px(6.))
        .items_center()
        .rounded(theme::RADIUS)
        .cursor_pointer()
        .text_size(px(13.))
        .when(main, |d| d.bg(p.accent).text_color(gpui::white()))
        .when(!main, |d| d.bg(p.hover).text_color(p.text))
        .hover(|s| s.opacity(0.85))
        .when_some(icon, |d, i| d.child(Icon::new(i).size(px(15.))))
        .child(label)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |w, _, _, cx| {
                cx.stop_propagation();
                on(w, cx)
            }),
        )
}

/// A small square icon button.
fn icon_button(id: impl Into<ElementId>, p: &Palette, icon: L, on: impl Fn(&mut ToolsWindow, &mut Context<ToolsWindow>) + 'static, cx: &mut Context<ToolsWindow>) -> Stateful<Div> {
    div()
        .id(id)
        .p(px(5.))
        .rounded(theme::RADIUS_SM)
        .cursor_pointer()
        .hover(|s| s.bg(p.hover))
        .child(Icon::new(icon).size(px(15.)).text_color(p.text))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |w, _, _, cx| {
                cx.stop_propagation();
                on(w, cx);
                cx.notify();
            }),
        )
}

/// A row of choices, the chosen one filled.
fn segmented<T: Copy + PartialEq + 'static>(id: &'static str, p: &Palette, now: T, options: Vec<(T, String)>, set: fn(&mut ToolsWindow, T), cx: &mut Context<ToolsWindow>) -> Div {
    let mut row = h_flex().gap(px(2.)).p(px(3.)).rounded(theme::RADIUS).bg(p.hover);
    for (i, (v, label)) in options.into_iter().enumerate() {
        let on = v == now;
        row = row.child(
            div()
                .id((id, i))
                .h(px(26.))
                .px(px(12.))
                .flex()
                .items_center()
                .rounded(theme::RADIUS_SM)
                .text_size(px(12.))
                .cursor_pointer()
                .when(on, |d| d.bg(p.card_bg).text_color(p.text))
                .when(!on, |d| d.text_color(p.text_secondary))
                .child(label)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |w, _, _, cx| {
                        set(w, v);
                        cx.notify();
                    }),
                ),
        );
    }
    row
}

fn option_row(p: &Palette, label: &'static str, control: impl IntoElement) -> Div {
    h_flex().gap(px(12.)).items_center().child(div().w(px(130.)).text_size(px(13.)).text_color(p.text_secondary).child(label)).child(control)
}

impl ToolsWindow {
    fn sidebar(&self, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let item = |id: (&'static str, usize), icon: L, label: &'static str, on: bool, cx: &mut Context<Self>, go: Option<Tool>| {
            h_flex()
                .id(id)
                .h(px(32.))
                .px(px(10.))
                .gap(px(8.))
                .items_center()
                .rounded(theme::RADIUS)
                .cursor_pointer()
                .text_size(px(13.))
                .when(on, |d| d.bg(p.selection).text_color(p.text))
                .when(!on, |d| d.text_color(p.text_secondary).hover(|s| s.bg(p.hover)))
                .child(Icon::new(icon).size(px(15.)).flex_shrink_0())
                .child(div().flex_1().min_w_0().truncate().child(label))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |w, _, _, cx| {
                        let files = w.files.clone();
                        w.show(go, files, cx);
                    }),
                )
        };
        let mut col = v_flex().id("tools-list").w(px(220.)).flex_shrink_0().h_full().overflow_y_scroll().p(px(10.)).gap(px(2.)).border_r_1().border_color(p.divider);
        col = col.child(item(("tools-home", 0), L::LayoutDashboard, t!("All tools"), self.tool.is_none(), cx, None));
        for g in GROUPS {
            col = col.child(div().pt(px(12.)).pb(px(4.)).px(px(10.)).text_size(px(11.)).text_color(p.text_tertiary).child(group_name(g).to_uppercase()));
            for (i, t) in Tool::ALL.into_iter().filter(|t| t.group() == g).enumerate() {
                let id = match g {
                    Group::Pdf => ("tools-pdf", i),
                    Group::Convert => ("tools-conv", i),
                    Group::Office => ("tools-office", i),
                    Group::Image => ("tools-img", i),
                };
                col = col.child(item(id, icon(t), name(t), self.tool == Some(t), cx, Some(t)));
            }
        }
        col = col.child(div().flex_1());
        if !self.jobs.is_empty() {
            col = col.child(div().pt(px(12.)).pb(px(4.)).px(px(10.)).text_size(px(11.)).text_color(p.text_tertiary).child(t!("JOBS")));
            let mut list = v_flex().id("tools-jobs").max_h(px(220.)).overflow_y_scroll().gap(px(6.));
            for j in &self.jobs {
                list = list.child(self.job_row(j, p, cx));
            }
            col = col.child(list);
        }
        col
    }

    fn job_row(&self, j: &Job, p: &Palette, cx: &mut Context<Self>) -> Div {
        let id = j.id;
        let head = h_flex()
            .gap(px(6.))
            .items_center()
            .child(Icon::new(icon(j.tool)).size(px(13.)).text_color(p.text_secondary))
            .child(div().flex_1().min_w_0().text_size(px(12.)).text_color(p.text).whitespace_nowrap().overflow_hidden().text_ellipsis().child(j.what.clone()));
        let mut row = v_flex().px(px(10.)).py(px(6.)).gap(px(4.)).rounded(theme::RADIUS).bg(p.hover);
        match &j.state {
            JobState::Running => {
                let cancel = j.cancel.clone();
                row = row.child(head.child(icon_button(("tools-job-x", id as usize), p, L::X, move |_, _| cancel.store(true, Ordering::Relaxed), cx))).child(
                    div().h(px(4.)).w_full().rounded_full().bg(p.border).child(div().h(px(4.)).w(relative(j.fraction())).rounded_full().bg(p.accent)),
                );
            }
            JobState::Done(files) => {
                let first = files.first().cloned();
                let (open, show) = (first.clone(), first);
                row = row
                    .child(head)
                    .child(
                        h_flex()
                            .gap(px(4.))
                            .child(div().flex_1().text_size(px(11.)).text_color(gpui::rgb(0x30D158)).child(t!("Done")))
                            .when_some(open, |d, f| d.child(icon_button(("tools-job-open", id as usize), p, L::ExternalLink, move |_, cx| cx.open_with_system(&f), cx)))
                            .when_some(show, |d, f| d.child(icon_button(("tools-job-show", id as usize), p, L::FolderOpen, move |_, _| crate::ui::reveal_file(f.clone()), cx))),
                    );
            }
            JobState::Failed(e) => {
                row = row.child(head).child(div().text_size(px(11.)).text_color(gpui::rgb(0xFF453A)).line_clamp(3).child(e.clone()));
            }
            JobState::Cancelled => {
                row = row.child(head).child(div().text_size(px(11.)).text_color(p.text_secondary).child(t!("Stopped")));
            }
        }
        row
    }

    fn grid(&self, p: &Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        const WIDTH: f32 = 210.;
        const PAD: f32 = 14.;
        const GAP: f32 = 6.;
        const ICON: f32 = 22.;
        const TITLE_LINE: f32 = 21.;
        const BODY_LINE: f32 = 18.;
        let inset = 2. * (PAD + 1.); // padding and border on both sides
        let text_height = |text: &'static str, size: f32, line: f32, weight: FontWeight| {
            let mut font = window.text_style().font();
            font.weight = weight;
            let run = TextRun { len: text.len(), font, color: p.text, background_color: None, underline: None, strikethrough: None };
            window.text_system().shape_text(text.into(), px(size), &[run], Some(px(WIDTH - inset)), None)
                .map(|lines| lines.iter().map(|l| f32::from(l.size(px(line)).height)).sum::<f32>())
                .unwrap_or(line)
        };
        let card_height = Tool::ALL.into_iter().map(|tool| {
            let title = text_height(name(tool), 14., TITLE_LINE, FontWeight::SEMIBOLD);
            let body = text_height(self.missing_office(tool).unwrap_or(about(tool)), 12., BODY_LINE, FontWeight::NORMAL);
            inset + ICON + 2. * GAP + title + body
        }).fold(176., f32::max);
        let fits = Tool::for_files(&self.files);
        let mut col = v_flex().gap(px(16.)).child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child(t!("Tools")));
        col = col.child(self.drop_zone(p, cx));
        for g in GROUPS {
            let mut row = h_flex().flex_wrap().gap(px(10.));
            for (i, t) in Tool::ALL.into_iter().filter(|t| t.group() == g).enumerate() {
                let no_office = self.missing_office(t);
                let dim = !self.files.is_empty() && !fits.contains(&t) || no_office.is_some();
                let id = match g {
                    Group::Pdf => ("tools-card-pdf", i),
                    Group::Convert => ("tools-card-conv", i),
                    Group::Office => ("tools-card-office", i),
                    Group::Image => ("tools-card-img", i),
                };
                row = row.child(
                    v_flex()
                        .id(id)
                        .w(px(WIDTH))
                        .h(px(card_height))
                        .flex_shrink_0()
                        .p(px(PAD))
                        .gap(px(GAP))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(p.border)
                        .when(dim, |d| d.opacity(0.4))
                        .when(!dim, |d| d.cursor_pointer().hover(|s| s.bg(p.hover)))
                        .child(Icon::new(icon(t)).size(px(ICON)).text_color(p.accent))
                        .child(div().w_full().text_size(px(14.)).line_height(px(TITLE_LINE)).font_weight(FontWeight::SEMIBOLD).child(name(t)))
                        .child(div().w_full().text_size(px(12.)).line_height(px(BODY_LINE)).font_weight(FontWeight::NORMAL).text_color(p.text_secondary).child(no_office.unwrap_or(about(t))))
                        .when(!dim, |d| {
                            d.on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |w, _, _, cx| {
                                    let files = w.files.clone();
                                    w.show(Some(t), files, cx);
                                }),
                            )
                        }),
                );
            }
            col = col.child(div().text_size(px(12.)).text_color(p.text_tertiary).child(group_name(g).to_uppercase())).child(row);
        }
        col
    }

    fn drop_zone(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let text = if self.files.is_empty() {
            t!("Drop files here").to_string()
        } else {
            let names: Vec<String> = self.files.iter().take(3).filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
            let more = self.files.len().saturating_sub(3);
            if more > 0 { format!("{} +{more}", names.join(", ")) } else { names.join(", ") }
        };
        h_flex()
            .h(px(72.))
            .px(px(18.))
            .gap(px(14.))
            .items_center()
            .rounded(px(12.))
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .child(Icon::new(L::Upload).size(px(22.)).text_color(p.text_secondary))
            .child(div().flex_1().min_w_0().text_size(px(13.)).text_color(p.text_secondary).whitespace_nowrap().overflow_hidden().text_ellipsis().child(text))
            .child(action("tools-choose", p, Some(L::FolderOpen), t!("Choose files").to_string(), false, |w, cx| w.choose_files(cx), cx))
    }

    fn file_list(&self, tool: Tool, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut col = v_flex().gap(px(4.));
        let n = self.files.len();
        for (i, f) in self.files.iter().enumerate() {
            let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let mut row = h_flex()
                .h(px(34.))
                .px(px(10.))
                .gap(px(8.))
                .items_center()
                .rounded(theme::RADIUS)
                .bg(p.hover)
                .child(div().w(px(22.)).text_size(px(12.)).text_color(p.text_tertiary).child(format!("{}", i + 1)))
                .child(Icon::new(if rf_tools::kind_of(f) == Some(rf_tools::Kind::Pdf) { L::FileText } else { L::Image }).size(px(15.)).text_color(p.text_secondary))
                .child(div().flex_1().min_w_0().text_size(px(13.)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(name));
            if tool.many() && n > 1 {
                row = row
                    .when(i > 0, |d| d.child(icon_button(("tools-file-up", i), p, L::ArrowUp, move |w, _| w.files.swap(i, i - 1), cx)))
                    .when(i + 1 < n, |d| d.child(icon_button(("tools-file-down", i), p, L::ArrowDown, move |w, _| w.files.swap(i, i + 1), cx)));
            }
            row = row.child(icon_button(
                ("tools-file-x", i),
                p,
                L::X,
                move |w, cx| {
                    if i < w.files.len() {
                        w.files.remove(i);
                    }
                    w.pages_for = None;
                    w.load_pages(cx);
                },
                cx,
            ));
            col = col.child(row);
        }
        col
    }

    fn options(&self, tool: Tool, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut col = v_flex().gap(px(10.));
        match tool {
            Tool::CompressPdf => {
                col = col.child(option_row(
                    p,
                    t!("Level"),
                    segmented("tools-level", p, self.level, vec![(Level::Low, t!("Light").to_string()), (Level::Medium, t!("Medium").to_string()), (Level::High, t!("Strong").to_string())], |w, v| w.level = v, cx),
                ));
            }
            Tool::ImagesToPdf => {
                col = col
                    .child(option_row(p, t!("Page"), segmented("tools-paper", p, self.layout.paper, vec![(Paper::A4, "A4".to_string()), (Paper::Fit, t!("As the picture").to_string())], |w, v| w.layout.paper = v, cx)))
                    .when(self.layout.paper == Paper::A4, |d| {
                        d.child(option_row(
                            p,
                            t!("Orientation"),
                            segmented(
                                "tools-orient",
                                p,
                                self.layout.orientation,
                                vec![(Orientation::Auto, t!("Auto").to_string()), (Orientation::Portrait, t!("Portrait").to_string()), (Orientation::Landscape, t!("Landscape").to_string())],
                                |w, v| w.layout.orientation = v,
                                cx,
                            ),
                        ))
                    })
                    .child(option_row(
                        p,
                        t!("Margin"),
                        segmented("tools-margin", p, self.layout.margin_mm as u32, vec![(0, t!("None").to_string()), (5, "5 mm".to_string()), (10, "10 mm".to_string()), (20, "20 mm".to_string())], |w, v| w.layout.margin_mm = v as f32, cx),
                    ));
            }
            Tool::PdfToImages => {
                col = col
                    .child(option_row(p, t!("Format"), segmented("tools-format", p, self.format, vec![(ImageFormat::Png, "PNG".to_string()), (ImageFormat::Jpg, "JPG".to_string())], |w, v| w.format = v, cx)))
                    .child(option_row(p, t!("Quality"), segmented("tools-dpi", p, self.dpi, vec![(96, "96 dpi".to_string()), (150, "150 dpi".to_string()), (300, "300 dpi".to_string())], |w, v| w.dpi = v, cx)));
            }
            Tool::SplitPdf => {
                col = col.child(option_row(p, t!("Split"), segmented("tools-split", p, self.each_page, vec![(true, t!("One file a page").to_string()), (false, t!("By page ranges").to_string())], |w, v| w.each_page = v, cx)));
                if !self.each_page {
                    let shown = if self.ranges.is_empty() { t!("e.g. 1-3, 5, 8-").to_string() } else { self.ranges.clone() };
                    col = col.child(option_row(
                        p,
                        t!("Pages"),
                        h_flex()
                            .gap(px(8.))
                            .items_center()
                            .child(div().text_size(px(13.)).text_color(if self.ranges.is_empty() { p.text_tertiary } else { p.text }).child(shown))
                            .child(action("tools-ranges", p, Some(L::Pencil), t!("Change").to_string(), false, |w, cx| w.ask_ranges(cx), cx)),
                    ));
                }
            }
            Tool::ConvertImage => {
                use rf_tools::images::Out;
                col = col.child(option_row(p, t!("Format"), segmented("tools-img-out", p, self.img_out, Out::ALL.iter().map(|o| (*o, o.ext().to_uppercase())).collect(), |w, v| w.img_out = v, cx)));
                if self.img_out == Out::Jpg {
                    col = col.child(option_row(p, t!("Quality"), segmented("tools-img-q", p, self.img_quality, vec![(95, t!("Best").to_string()), (85, t!("Good").to_string()), (70, t!("Small").to_string())], |w, v| w.img_quality = v, cx)));
                }
            }
            Tool::ShrinkImage => {
                use rf_tools::images::Size as S;
                col = col
                    .child(option_row(
                        p,
                        t!("Size"),
                        segmented(
                            "tools-img-size",
                            p,
                            self.img_size,
                            vec![(S::Same, t!("Same").to_string()), (S::Percent(75), "75%".to_string()), (S::Percent(50), "50%".to_string()), (S::Longest(1920), "1920 px".to_string()), (S::Longest(1280), "1280 px".to_string())],
                            |w, v| w.img_size = v,
                            cx,
                        ),
                    ))
                    .child(option_row(p, t!("Quality"), segmented("tools-img-q", p, self.img_quality, vec![(90, t!("Best").to_string()), (80, t!("Good").to_string()), (60, t!("Small").to_string())], |w, v| w.img_quality = v, cx)));
            }
            Tool::MergeWord => {
                col = col.child(option_row(
                    p,
                    t!("Each document"),
                    segmented("tools-word-break", p, self.page_breaks, vec![(true, t!("From a new page").to_string()), (false, t!("Right after the last").to_string())], |w, v| w.page_breaks = v, cx),
                ));
            }
            Tool::MergeSheets => {
                col = col.child(option_row(
                    p,
                    t!("Put together"),
                    segmented("tools-sheets-how", p, self.sheets_append, vec![(true, t!("Rows in one sheet").to_string()), (false, t!("A sheet each").to_string())], |w, v| w.sheets_append = v, cx),
                ));
                if self.sheets_append {
                    col = col
                        .child(option_row(
                            p,
                            t!("File name column"),
                            segmented("tools-sheets-src", p, self.sheets_source, vec![(true, t!("Add").to_string()), (false, t!("None").to_string())], |w, v| w.sheets_source = v, cx),
                        ))
                        .child(div().text_size(px(12.)).text_color(p.text_secondary).child(t!("Columns are matched by the heading in their first row, whatever their order in each file.")));
                }
            }
            Tool::OfficeToPdf | Tool::PdfToWord if self.missing_office(tool).is_some() => {}
            Tool::OfficeToPdf | Tool::PdfToWord => {
                col = col.child(div().text_size(px(12.)).text_color(p.text_secondary).child(t!("Office opens the files hidden, read-only and with their macros off; a file that wants a password is skipped with an error.")));
            }
            Tool::ImageText if self.reads_vi == Some(false) => {
                col = col.child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.text_secondary)
                        .child(t!("Windows cannot read Vietnamese yet: add Vietnamese in Settings › Time & language › Language & region (its text recognition comes with it). Other languages Windows has are read now.")),
                );
            }
            _ => {}
        }
        col
    }

    /// Draw and sign: the page drawn big into a temporary picture, opened to draw on; Done keeps its marks here.
    fn draw_page(&mut self, page: u32, cx: &mut Context<Self>) {
        let Some(file) = self.files.first().cloned() else { return };
        let marks = self.drawn.get(&page).map(|(m, _)| m.clone()).unwrap_or_default();
        let me = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let made = cx
                .background_executor()
                .spawn(async move {
                    let pdf = rf_tools::render::open(&file, None).map_err(|e| e.to_string())?;
                    let bgra = pdf.render(page - 1, 1400).map_err(|e| format!("{e:#}"))?;
                    let img = rf_tools::render::to_rgba(bgra).ok_or("the page")?;
                    let size = img.dimensions();
                    let path = std::env::temp_dir().join(format!("islet-page-{}-{page}.png", std::process::id()));
                    img.save(&path).map_err(|e| e.to_string())?;
                    Ok::<_, String>((path, size))
                })
                .await;
            let _ = cx.update(|cx| match made {
                Ok((path, size)) => {
                    let title = format!("{} {page}", t!("Draw on page"));
                    super::shot_window::open_page(
                        path,
                        title,
                        marks,
                        move |marks, cx| {
                            let _ = me.update(cx, |w, cx| {
                                w.drawn.insert(page, (marks, size));
                                w.said = None;
                                cx.notify();
                            });
                        },
                        cx,
                    );
                }
                Err(e) => {
                    let _ = me.update(cx, |w, cx| {
                        w.said = Some(e);
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    /// Draw and sign: the pages, each with Draw (a pencil on the pages drawn on).
    fn draw_view(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut grid = h_flex().flex_wrap().gap(px(12.));
        for page in 1..=self.page_count {
            let drawn = self.drawn.get(&page).is_some_and(|(m, _)| !m.is_empty());
            let face = match self.pages.get(&page) {
                Some(img) => div().w(px(110.)).h(px(150.)).flex().items_center().justify_center().child(gpui_kit::img(img.clone()).max_w(px(110.)).max_h(px(150.)).object_fit(ObjectFit::Contain)),
                None => div().w(px(110.)).h(px(150.)).rounded(theme::RADIUS_SM).bg(p.hover),
            };
            grid = grid.child(
                v_flex()
                    .id(("draw-page", page as usize))
                    .p(px(8.))
                    .gap(px(4.))
                    .items_center()
                    .rounded(theme::RADIUS)
                    .border_1()
                    .border_color(if drawn { p.accent } else { p.border })
                    .cursor_pointer()
                    .hover(|s| s.bg(p.hover))
                    .child(face)
                    .child(
                        h_flex()
                            .gap(px(4.))
                            .items_center()
                            .text_size(px(11.))
                            .text_color(p.text_secondary)
                            .when(drawn, |d| d.child(Icon::new(L::Pencil).size(px(11.)).text_color(p.accent)))
                            .child(format!("{} {page}", t!("Page"))),
                    )
                    .on_mouse_down(MouseButton::Left, cx.listener(move |w, _, _, cx| w.draw_page(page, cx))),
            );
        }
        v_flex().gap(px(10.)).child(div().text_size(px(12.)).text_color(p.text_secondary).child(t!("Click a page to draw, write or sign on it; then Run."))).child(grid)
    }

    fn ask_ranges(&mut self, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let current = self.ranges.clone();
        // (the prompt opens over the window the page is in, after this click is done with it)
        cx.defer(move |cx| {
            let Some(h) = cx.active_window() else { return };
            let _ = h.update(cx, move |_, window, cx| {
                crate::ui::prompt::ask_text(
                    t!("Pages"),
                    Some(t!("Write the pages as 1-3, 5, 8-").to_string()),
                    current,
                    "1-3, 5".to_string(),
                    t!("OK"),
                    Box::new(move |text, _, cx| {
                        let text = text.trim().to_string();
                        let _ = me.update(cx, |w, cx| {
                            w.ranges = text;
                            cx.notify();
                        });
                    }),
                    window,
                    cx,
                );
            });
        });
    }

    /// The pages to arrange: each with its turn, ← → to move it, ⟲ ⟳ to turn it, × to take it out.
    fn arrange_view(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut grid = h_flex().flex_wrap().gap(px(12.));
        let n = self.picks.len();
        for (i, pick) in self.picks.iter().enumerate() {
            let q = pick.turns.rem_euclid(4);
            let shown = if q == 0 { self.pages.get(&pick.page) } else { self.turned.get(&(pick.page, q)) };
            let face = match shown {
                Some(img) => div().w(px(110.)).h(px(150.)).flex().items_center().justify_center().child(gpui_kit::img(img.clone()).max_w(px(110.)).max_h(px(150.)).object_fit(ObjectFit::Contain)),
                None => div().w(px(110.)).h(px(150.)).rounded(theme::RADIUS_SM).bg(p.hover),
            };
            let tools = h_flex()
                .gap(px(0.))
                .when(i > 0, |d| d.child(icon_button(("pg-left", i), p, L::ChevronLeft, move |w, _| w.picks.swap(i, i - 1), cx)))
                .child(icon_button(("pg-ccw", i), p, L::RotateCcw, move |w, _| w.turn(i, -1), cx))
                .child(icon_button(("pg-cw", i), p, L::RotateCw, move |w, _| w.turn(i, 1), cx))
                .child(icon_button(
                    ("pg-x", i),
                    p,
                    L::Trash,
                    move |w, _| {
                        if i < w.picks.len() {
                            w.picks.remove(i);
                        }
                    },
                    cx,
                ))
                .when(i + 1 < n, |d| d.child(icon_button(("pg-right", i), p, L::ChevronRight, move |w, _| w.picks.swap(i, i + 1), cx)));
            grid = grid.child(
                v_flex()
                    .p(px(8.))
                    .gap(px(4.))
                    .items_center()
                    .rounded(theme::RADIUS)
                    .border_1()
                    .border_color(p.border)
                    .child(face)
                    .child(div().text_size(px(11.)).text_color(p.text_secondary).child(format!("{} {}", t!("Page"), pick.page)))
                    .child(tools),
            );
        }
        let reset = action(
            "tools-arrange-reset",
            p,
            Some(L::Undo2),
            t!("Start over").to_string(),
            false,
            |w, cx| {
                w.picks = (1..=w.page_count).map(|page| PagePick { page, turns: 0 }).collect();
                cx.notify();
            },
            cx,
        );
        v_flex().gap(px(10.)).child(h_flex().gap(px(10.)).items_center().child(div().text_size(px(12.)).text_color(p.text_secondary).child(format!("{} / {} {}", n, self.page_count, t!("pages kept")))).child(reset)).child(grid)
    }

    fn viewer(&self, p: &Palette) -> Div {
        let mut col = v_flex().gap(px(14.)).items_center();
        for page in 1..=self.page_count {
            col = col.child(match self.pages.get(&page) {
                Some(img) => div().shadow_md().child(gpui_kit::img(img.clone()).w(px(680.)).object_fit(ObjectFit::Contain)),
                None => div().w(px(680.)).h(px(880.)).bg(p.hover),
            });
        }
        col
    }

    fn tool_page(&self, tool: Tool, p: &Palette, cx: &mut Context<Self>) -> Div {
        let head = h_flex()
            .gap(px(12.))
            .items_center()
            .child(Icon::new(icon(tool)).size(px(26.)).text_color(p.accent))
            .child(v_flex().child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(name(tool))).child(div().text_size(px(12.)).text_color(p.text_secondary).child(about(tool))));
        let mut col = v_flex().gap(px(16.)).child(head);
        if self.files.is_empty() || tool.many() {
            col = col.child(self.drop_zone(p, cx));
        } else {
            col = col.child(
                h_flex()
                    .gap(px(10.))
                    .items_center()
                    .child(div().flex_1().child(self.file_list(tool, p, cx)))
                    .child(action("tools-other", p, Some(L::FolderOpen), t!("Another file").to_string(), false, |w, cx| w.choose_files(cx), cx)),
            );
        }
        if tool.many() && !self.files.is_empty() {
            col = col.child(self.file_list(tool, p, cx));
        }
        if tool == Tool::ViewPdf {
            if let Some(s) = &self.said {
                col = col.child(div().text_size(px(13.)).text_color(gpui::rgb(0xFF453A)).child(s.clone()));
            }
            return col.child(self.viewer(p));
        }
        if tool == Tool::ArrangePdf && !self.files.is_empty() {
            col = col.child(self.arrange_view(p, cx));
        }
        if tool == Tool::DrawPdf && !self.files.is_empty() {
            col = col.child(self.draw_view(p, cx));
        }
        col = col.child(self.options(tool, p, cx));
        let ready = self.task().is_ok();
        col.child(
            h_flex()
                .gap(px(12.))
                .items_center()
                .child(action("tools-run", p, Some(L::Play), t!("Run").to_string(), true, |w, cx| w.run(cx), cx).when(!ready, |d| d.opacity(0.5)))
                .when_some(self.said.clone(), |d, s| d.child(div().text_size(px(13.)).text_color(gpui::rgb(0xFF453A)).child(s)))
                .child(div().text_size(px(12.)).text_color(p.text_tertiary).child(t!("The result goes beside the file; the file itself is never changed."))),
        )
    }
}

impl Render for ToolsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(window);
        // what the island asked for since the last frame (the page was already open)
        if let Some((tool, files)) = take_request() {
            self.open_with(tool, files, cx);
        }
        let main = match self.tool {
            None => self.grid(&p, window, cx),
            Some(t) => self.tool_page(t, &p, cx),
        };
        let drop_fill = p.hover;
        // a page of the main window, as Settings is: the list of tools at the left, the chosen one at the right (the window's title
        // bar, tabs and the content's card are the window's)
        h_flex()
            .size_full()
            .text_color(p.text)
            .child(self.sidebar(&p, cx))
            .child(
                div()
                    .id("tools-main")
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .overflow_y_scroll()
                    .p(px(24.))
                    .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(drop_fill))
                    .on_drop(cx.listener(|w, paths: &ExternalPaths, _, cx| w.add(paths.paths().to_vec(), cx)))
                    .child(main),
            )
    }
}

struct StandaloneToolsHandle(Option<AnyWindowHandle>);
impl Global for StandaloneToolsHandle {}

struct StandaloneToolsWin {
    inner: Entity<ToolsWindow>,
    last_dark: Option<bool>,
}

impl Render for StandaloneToolsWin {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply_window_style(window, cx);
        let p = Palette::for_window(window);
        if self.last_dark != Some(p.dark) {
            self.last_dark = Some(p.dark);
            let h = crate::ui::hwnd_of(window);
            if h != 0 {
                rf_win::window::set_dark_mode(h, p.dark);
            }
        }
        window.set_window_title(t!("Tools"));
        v_flex()
            .size_full()
            .bg(p.window_bg)
            .text_color(p.text)
            .child(
                gpui_kit::component::TitleBar::new()
                    .h(theme::TITLEBAR_H)
                    .bg(p.titlebar_bg)
                    .border_color(gpui_kit::transparent_black())
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(Icon::new(L::Wrench).size(px(14.)).text_color(p.accent))
                            .child(t!("Tools")),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .bg(p.content_bg)
                    .rounded_tl(px(8.))
                    .border_t_1()
                    .border_l_1()
                    .border_color(p.border)
                    .child(self.inner.clone()),
            )
    }
}

/// Opens the office tools in a standalone window (used by Islet Next).
pub fn open_standalone(tool: Option<Tool>, files: Vec<PathBuf>, cx: &mut App) -> Option<AnyWindowHandle> {
    request(tool, files);
    if let Some(handle) = cx.try_global::<StandaloneToolsHandle>().and_then(|h| h.0)
        && handle
            .update(cx, |root, window, cx| {
                window.activate_window();
                if let Ok(win) = root.downcast::<StandaloneToolsWin>() {
                    win.update(cx, |me, cx| {
                        me.inner.update(cx, |_, cx| cx.notify());
                        cx.notify();
                    });
                }
            })
            .is_ok()
    {
        crate::ui::raise(handle, cx);
        return Some(handle);
    }
    let (w, h) = (px(940.), px(660.));
    let bounds = match cx.primary_display().map(|d| d.bounds()) {
        Some(d) => Bounds::new(point(d.origin.x + (d.size.width - w) / 2., d.origin.y + (d.size.height - h) / 2.), size(w, h)),
        None => Bounds::new(point(px(100.), px(100.)), size(w, h)),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(680.), px(480.))),
        window_background: theme::cleartype_material(WindowBackgroundAppearance::MicaBackdrop),
        focus: true,
        show: true,
        ..gpui_kit::component::TitleBar::window_options()
    };
    match crate::ui::open_root_window_now(opts, cx, |_, cx| {
        let inner = cx.new(ToolsWindow::page);
        cx.new(|_| StandaloneToolsWin { inner, last_dark: None })
    }) {
        Ok((handle, _)) => {
            cx.set_global(StandaloneToolsHandle(Some(handle)));
            crate::ui::raise(handle, cx);
            Some(handle)
        }
        Err(e) => {
            log::warn!("islet: cannot open standalone tools window: {e:#}");
            None
        }
    }
}

#[cfg(test)]
mod page_tests {
    use super::{ARG, Tool, message, parse_message};
    use std::path::PathBuf;

    #[test]
    fn the_tools_message_carries_the_tool_and_the_files() {
        let files = vec![PathBuf::from(r"C:\Users\a\b c.pdf"), PathBuf::from(r"D:\x.png")];
        let msg = message(Some(Tool::ALL[3]), &files);
        assert_eq!(parse_message(&msg), Some((Some(Tool::ALL[3]), files)));
        assert_eq!(parse_message(&message(None, &[])), Some((None, vec![])));
        // a number that is no tool opens the list; anything else is not a tools message
        assert_eq!(parse_message(&format!("{ARG}99")), Some((None, vec![])));
        assert_eq!(parse_message(r"C:\Users"), None);
        // one line: the pipe to a running window carries a message a line
        assert!(!message(Some(Tool::ALL[3]), &[PathBuf::from(r"C:\a.pdf"), PathBuf::from(r"C:\b.pdf")]).contains('\n'));
    }
}
