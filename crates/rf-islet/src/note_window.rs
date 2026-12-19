//! A note in a window of its own (Islet's note editor): a title, the text (with Markdown marks from the formatting buttons, shown
//! formatted in the preview), the things to do (ticked or not), its folder, a reminder (once or every day), its pictures, Cancel and
//! Save. Opened from the island's Notes tab; an ordinary window (it can be moved, sized and minimised), so the island goes back to
//! its pill while the note is written. The note lives in the island's notebook: Save (or closing the window) writes it there and to
//! disk.

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName as L;
use gpui_kit::component::input::Input;
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Icon, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::clock;
use super::island::Island;
use super::notes::{self, Check, Draft, Note, Remind};
use crate::t;
use crate::ui::theme::{self, WindowPalette as Palette};

/// The pictures a note takes, by their file name's ending.
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

/// How a note reminds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    Off,
    /// Once, at the next time of day set.
    Once,
    Daily,
}

pub struct NoteWindow {
    island: WeakEntity<Island>,
    id: u64,
    title: Entity<InputState>,
    body: Entity<TextareaState>,
    checks: Vec<(bool, Entity<InputState>)>,
    adding: Entity<InputState>,
    folder: Option<u64>,
    /// The name of a new folder, while it is typed.
    new_folder: Option<Entity<InputState>>,
    when: When,
    /// The reminder's time of day (local).
    at: (u8, u8),
    /// The reminder as it was opened (kept as it is when it was not touched: a snoozed one keeps its time).
    remind_was: Option<Remind>,
    images: Vec<String>,
    /// The text shown formatted instead of the editor.
    preview: bool,
    /// Cancel was chosen: closing writes nothing.
    cancelled: bool,
    _subs: Vec<Subscription>,
    /// The folders (id, name), as the island had them; the window never reads the island while it draws (the island may be in the
    /// middle of an update then, and reading it would end the process).
    folders: Vec<(u64, String)>,
}

/// Opens note `id` (`note`: what it holds now; `None` for a new one) in a window of its own.
pub fn open(island: WeakEntity<Island>, id: u64, note: Option<Note>, folders: Vec<(u64, String)>, cx: &mut App) -> Option<AnyWindowHandle> {
    let (w, h) = (px(500.), px(640.));
    let bounds = match cx.primary_display().map(|d| d.bounds()) {
        Some(d) => Bounds::new(point(d.origin.x + (d.size.width - w) / 2., d.origin.y + (d.size.height - h) / 2.), size(w, h)),
        None => Bounds::new(point(px(120.), px(120.)), size(w, h)),
    };
    let name = note.as_ref().and_then(|n| n.title(40)).unwrap_or_else(|| t!("New note").to_string());
    // dressed as the app's own windows (Properties, the file manager): its title bar in the theme's colours, the window's material
    // (Mica, or the plain colour the user chose) behind, the note on a card over it; the theme's colours come from the palette
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(380.), px(420.))),
        window_background: theme::cleartype_material(WindowBackgroundAppearance::MicaBackdrop),
        focus: true,
        show: true,
        // (the name the taskbar and Alt+Tab show)
        titlebar: Some(TitlebarOptions { title: Some(name.into()), ..TitleBar::title_bar_options() }),
        ..TitleBar::window_options()
    };
    match crate::ui::open_root_window_now(opts, cx, move |window, cx| cx.new(|cx| NoteWindow::new(island, id, note, folders, window, cx))) {
        Ok((handle, _)) => {
            crate::ui::raise(handle, cx);
            Some(handle)
        }
        Err(e) => {
            log::warn!("islet: cannot open the note window: {e:#}");
            None
        }
    }
}

/// Whether a file is a picture a note takes.
fn is_picture(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| PICTURES.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// A name for a new picture of note `id` (unique in its folder).
fn picture_name(ext: &str) -> String {
    format!("{}-{:04x}.{ext}", chrono::Utc::now().timestamp_millis(), rand_tail())
}

fn rand_tail() -> u16 {
    use std::sync::atomic::{AtomicU16, Ordering};
    static N: AtomicU16 = AtomicU16::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

impl NoteWindow {
    fn new(island: WeakEntity<Island>, id: u64, note: Option<Note>, folders: Vec<(u64, String)>, window: &mut Window, cx: &mut Context<Self>) -> NoteWindow {
        let note = note.unwrap_or_else(|| Note::blank(id, 0));
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Title")).default_value(note.title.clone()));
        let body = cx.new(|cx| {
            let mut st = TextareaState::new(window, cx).rows(8);
            st.set_value(note.text.clone(), window, cx);
            st
        });
        let adding = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Add a thing to do")));
        let mut subs = Vec::new();
        // Enter in the "add" row adds the thing to do and stays there for the next one
        subs.push(cx.subscribe_in(&adding, window, |me, _, e: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = e {
                me.add_check(window, cx);
            }
        }));
        let (when, at) = match note.remind {
            Some(Remind { daily: Some(t), .. }) => (When::Daily, t),
            Some(Remind { at_ms, .. }) => {
                use chrono::Timelike as _;
                let local = chrono::DateTime::from_timestamp_millis(at_ms).map(|d| d.with_timezone(&chrono::Local)).unwrap_or_else(chrono::Local::now);
                (When::Once, (local.hour() as u8, local.minute() as u8))
            }
            None => {
                use chrono::Timelike as _;
                let now = chrono::Local::now();
                (When::Off, clock::stepped(now.hour() as u8, now.minute() as u8, 60))
            }
        };
        let mut me = NoteWindow {
            island,
            id,
            title,
            body,
            checks: Vec::new(),
            adding,
            folder: note.folder,
            new_folder: None,
            when,
            at,
            remind_was: note.remind,
            images: note.images.clone(),
            preview: false,
            cancelled: false,
            _subs: subs,
            folders,
        };
        for c in &note.checklist {
            me.push_check(c.done, &c.text, window, cx);
        }
        // the window's close button keeps what was written (Cancel does not)
        let handle = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            let _ = handle.update(cx, |me, cx| {
                if !me.cancelled {
                    me.save(cx);
                    let _ = me.island.update(cx, |isl, _| isl.note_window_closed(me.id));
                }
            });
            true
        });
        me.title.update(cx, |st, cx| st.focus(window, cx));
        me
    }

    fn push_check(&mut self, done: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_string();
        let st = cx.new(|cx| InputState::new(window, cx).default_value(text));
        self.checks.push((done, st));
    }

    fn add_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.adding.read(cx).value().to_string();
        if text.trim().is_empty() || self.checks.len() >= notes::MAX_CHECKS {
            return;
        }
        self.push_check(false, &text, window, cx);
        self.adding.update(cx, |st, cx| st.set_value("", window, cx));
        cx.notify();
    }

    /// The reminder as set now.
    fn remind(&self) -> Option<Remind> {
        let (h, m) = self.at;
        match self.when {
            When::Off => None,
            When::Daily => match self.remind_was {
                Some(r) if r.daily == Some((h, m)) => Some(r),
                _ => Some(Remind { at_ms: Island::next_daily_ms(h, m), daily: Some((h, m)) }),
            },
            When::Once => match self.remind_was {
                Some(r) if r.daily.is_none() && self.at_of(r) == Some((h, m)) => Some(r),
                _ => Some(Remind { at_ms: Island::next_daily_ms(h, m), daily: None }),
            },
        }
    }

    fn at_of(&self, r: Remind) -> Option<(u8, u8)> {
        use chrono::Timelike as _;
        chrono::DateTime::from_timestamp_millis(r.at_ms).map(|d| d.with_timezone(&chrono::Local)).map(|d| (d.hour() as u8, d.minute() as u8))
    }

    /// Writes the note into the island's notebook (and to disk).
    fn save(&mut self, cx: &mut Context<Self>) {
        let draft = Draft {
            title: self.title.read(cx).value().to_string(),
            text: self.body.read(cx).value().to_string(),
            checklist: self.checks.iter().map(|(done, st)| Check { text: st.read(cx).value().to_string(), done: *done }).collect(),
            folder: self.folder,
            remind: self.remind(),
            images: self.images.clone(),
        };
        let id = self.id;
        let _ = self.island.update(cx, |me, cx| me.note_from_window(id, &draft, cx));
    }

    fn close(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        if keep {
            self.save(cx);
        } else {
            let id = self.id;
            let _ = self.island.update(cx, |isl, _| isl.prune_note_pictures(id));
        }
        self.cancelled = true;
        let _ = self.island.update(cx, |me, _| me.note_window_closed(self.id));
        window.remove_window();
    }

    // ---- formatting

    /// A mark round the selection (or taken off), as Markdown.
    fn mark(&mut self, mark: &'static str, line: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.preview = false;
        self.body.update(cx, |st, cx| {
            let sel = st.selected_text().to_string();
            let new = if line { notes::toggle_prefix(&sel, mark) } else { notes::toggle_mark(&sel, mark) };
            st.replace(new, window, cx);
            st.focus(window, cx);
        });
        cx.notify();
    }

    // ---- folders

    /// The folders again from the island (after this window changed them: never while drawing).
    fn refresh_folders(&mut self, cx: &mut Context<Self>) {
        if let Ok(f) = self.island.update(cx, |isl, _| isl.folder_names()) {
            self.folders = f;
        }
    }

    fn start_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let st = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Folder name")));
        self._subs.push(cx.subscribe_in(&st, window, |me, st, e: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = e {
                let name = st.read(cx).value().to_string();
                let made = me.island.update(cx, |isl, cx| isl.folder_add(&name, cx)).ok().flatten();
                me.refresh_folders(cx);
                if made.is_some() {
                    me.folder = made;
                }
                me.new_folder = None;
                cx.notify();
            }
        }));
        st.update(cx, |s, cx| s.focus(window, cx));
        self.new_folder = Some(st);
        cx.notify();
    }

    // ---- pictures

    /// Copies pictures into the note's folder.
    fn add_pictures(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(dir) = notes::images_dir(self.id) else { return };
        let _ = std::fs::create_dir_all(&dir);
        for p in paths.into_iter().filter(|p| is_picture(p)) {
            if self.images.len() >= notes::MAX_IMAGES {
                break;
            }
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
            let name = picture_name(&ext);
            match std::fs::copy(&p, dir.join(&name)) {
                Ok(_) => self.images.push(name),
                Err(e) => log::warn!("islet: cannot take the picture {}: {e}", p.display()),
            }
        }
        cx.notify();
    }

    fn pick_pictures(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t!("Add pictures").into()) });
        cx.spawn(async move |me, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = me.update(cx, |me, cx| me.add_pictures(paths, cx));
            }
        })
        .detach();
    }

    /// A picture (or picture files) from the clipboard.
    fn paste_picture(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else { return };
        let mut files = Vec::new();
        for e in item.entries() {
            match e {
                ClipboardEntry::Image(i) => {
                    let Some(dir) = notes::images_dir(self.id) else { return };
                    let _ = std::fs::create_dir_all(&dir);
                    let ext = match &i.format {
                        f if *f == ImageFormat::JPEG => "jpg",
                        f if *f == ImageFormat::GIF => "gif",
                        f if *f == ImageFormat::WEBP => "webp",
                        f if *f == ImageFormat::BMP => "bmp",
                        _ => "png",
                    };
                    let name = picture_name(ext);
                    if self.images.len() < notes::MAX_IMAGES && std::fs::write(dir.join(&name), &i.bytes).is_ok() {
                        self.images.push(name);
                    }
                }
                ClipboardEntry::ExternalPaths(p) => files.extend(p.paths().iter().cloned()),
                ClipboardEntry::String(_) => {}
            }
        }
        self.add_pictures(files, cx);
    }

    fn remove_picture(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.images.len() {
            let name = self.images.remove(i);
            // (the file goes when the note is saved without it: Cancel keeps it)
            let _ = name;
        }
        cx.notify();
    }
}

impl Render for NoteWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply_window_style(window, cx);
        let p = Palette::for_window(window);
        let section = |icon: L, text: &'static str| {
            h_flex().gap(px(8.)).items_center().pt(px(6.)).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(Icon::new(icon).size(px(16.))).child(text)
        };
        let field = || div().w_full().rounded(theme::RADIUS).bg(p.card_bg).border_1().border_color(p.border);
        let tool = |id: (&'static str, usize), icon: L, on: bool| {
            div()
                .id(id)
                .p(px(6.))
                .rounded(theme::RADIUS_SM)
                .cursor_pointer()
                .when(on, |d| d.bg(p.hover))
                .hover(|s| s.bg(p.hover))
                .child(Icon::new(icon).size(px(15.)).text_color(p.text))
        };
        let pill = |id: (&'static str, usize), text: String, on: bool| {
            div()
                .id(id)
                .px(px(10.))
                .py(px(4.))
                .rounded_full()
                .cursor_pointer()
                .text_size(px(12.))
                .when(on, |d| d.bg(p.accent).text_color(p.accent_text))
                .when(!on, |d| d.bg(p.card_bg).border_1().border_color(p.border).text_color(p.text).hover(|s| s.bg(p.hover)))
                .child(text)
        };

        // the text: the formatting buttons, then the editor or the preview
        let tools = h_flex()
            .gap(px(2.))
            .items_center()
            .child(tool(("note-fmt", 0), L::Bold, false).on_click(cx.listener(|me, _, w, cx| me.mark("**", false, w, cx))))
            .child(tool(("note-fmt", 1), L::Italic, false).on_click(cx.listener(|me, _, w, cx| me.mark("_", false, w, cx))))
            .child(tool(("note-fmt", 2), L::Strikethrough, false).on_click(cx.listener(|me, _, w, cx| me.mark("~~", false, w, cx))))
            .child(tool(("note-fmt", 3), L::Heading, false).on_click(cx.listener(|me, _, w, cx| me.mark("## ", true, w, cx))))
            .child(tool(("note-fmt", 4), L::List, false).on_click(cx.listener(|me, _, w, cx| me.mark("- ", true, w, cx))))
            .child(div().flex_1())
            .child(tool(("note-fmt", 5), L::Eye, self.preview).on_click(cx.listener(|me, _, _, cx| {
                me.preview = !me.preview;
                cx.notify();
            })));
        let text_box = if self.preview {
            let md = self.body.read(cx).value().to_string();
            field().h(px(200.)).p(px(10.)).text_size(px(14.)).child(div().id("note-preview").size_full().overflow_y_scroll().child(TextView::markdown("note-md", md)))
        } else {
            field().h(px(200.)).p(px(10.)).text_size(px(14.)).child(Textarea::new(&self.body).h_full().appearance(false))
        };

        // the things to do
        let mut list = v_flex().gap(px(4.));
        for (i, (done, st)) in self.checks.iter().enumerate() {
            let done = *done;
            list = list.child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .pl(px(8.))
                    .pr(px(4.))
                    .rounded(theme::RADIUS)
                    .bg(p.card_bg)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .id(("note-check", i))
                            .cursor_pointer()
                            .child(Icon::new(if done { L::CircleCheck } else { L::Circle }).size(px(18.)).text_color(if done { p.accent } else { p.text_secondary }))
                            .on_click(cx.listener(move |me, _, _, cx| {
                                if let Some(c) = me.checks.get_mut(i) {
                                    c.0 = !c.0;
                                }
                                cx.notify();
                            })),
                    )
                    .child(div().flex_1().min_w_0().when(done, |d| d.line_through().text_color(p.text_secondary)).child(Input::new(st).appearance(false)))
                    .child(
                        div()
                            .id(("note-check-x", i))
                            .p(px(4.))
                            .rounded(theme::RADIUS_SM)
                            .cursor_pointer()
                            .hover(|s| s.bg(p.hover))
                            .child(Icon::new(L::X).size(px(14.)).text_color(p.text_secondary))
                            .on_click(cx.listener(move |me, _, _, cx| {
                                if i < me.checks.len() {
                                    me.checks.remove(i);
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        list = list.child(
            h_flex()
                .gap(px(8.))
                .items_center()
                .pl(px(8.))
                .pr(px(4.))
                .rounded(theme::RADIUS)
                .bg(p.card_bg)
                .border_1()
                .border_color(p.border)
                .child(Icon::new(L::Circle).size(px(18.)).text_color(p.text_tertiary))
                .child(div().flex_1().min_w_0().child(Input::new(&self.adding).appearance(false)))
                .child(
                    div()
                        .id("note-check-add")
                        .p(px(4.))
                        .rounded(theme::RADIUS_SM)
                        .cursor_pointer()
                        .hover(|s| s.bg(p.hover))
                        .child(Icon::new(L::Plus).size(px(14.)).text_color(p.text))
                        .on_click(cx.listener(|me, _, window, cx| me.add_check(window, cx))),
                ),
        );

        // the folder: none, or one of the folders (a right click on one removes it), or a new one
        let folders = self.folders.clone();
        let mut folder_row = h_flex().flex_wrap().gap(px(6.)).items_center().child(pill(("note-folder-none", 0), t!("General").to_string(), self.folder.is_none()).on_click(cx.listener(|me, _, _, cx| {
            me.folder = None;
            cx.notify();
        })));
        for (i, (id, name)) in folders.iter().enumerate() {
            let id = *id;
            folder_row = folder_row.child(
                pill(("note-folder", i), name.clone(), self.folder == Some(id))
                    .on_click(cx.listener(move |me, _, _, cx| {
                        me.folder = Some(id);
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |me, _, _, cx| {
                            let _ = me.island.update(cx, |isl, cx| isl.folder_remove(id, cx));
                            me.refresh_folders(cx);
                            if me.folder == Some(id) {
                                me.folder = None;
                            }
                            cx.notify();
                        }),
                    ),
            );
        }
        folder_row = match &self.new_folder {
            Some(st) => folder_row.child(div().w(px(150.)).rounded_full().px(px(8.)).bg(p.card_bg).border_1().border_color(p.accent).text_size(px(12.)).child(Input::new(st).appearance(false))),
            None if folders.len() < super::folders::MAX_FOLDERS => folder_row.child(pill(("note-folder-new", 0), format!("+ {}", t!("New folder")), false).on_click(cx.listener(|me, _, w, cx| me.start_folder(w, cx)))),
            None => folder_row,
        };

        // the reminder: off, once, every day; its time
        let when = |id: usize, text: &'static str, w: When| {
            pill(("note-when", id), text.to_string(), self.when == w).on_click(cx.listener(move |me, _, _, cx| {
                me.when = w;
                cx.notify();
            }))
        };
        let mut remind_row = h_flex().flex_wrap().gap(px(6.)).items_center().child(when(0, t!("Off"), When::Off)).child(when(1, t!("Once"), When::Once)).child(when(2, t!("Every day"), When::Daily));
        if self.when != When::Off {
            let (h, m) = self.at;
            let step = |id: usize, icon: L, by: i32| {
                div()
                    .id(("note-at", id))
                    .p(px(4.))
                    .rounded(theme::RADIUS_SM)
                    .cursor_pointer()
                    .hover(|s| s.bg(p.hover))
                    .child(Icon::new(icon).size(px(13.)).text_color(p.text))
                    .on_click(cx.listener(move |me, _, _, cx| {
                        me.at = clock::stepped(me.at.0, me.at.1, by);
                        cx.notify();
                    }))
            };
            remind_row = remind_row
                .child(div().w(px(10.)))
                .child(step(0, L::Minus, -60))
                .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(format!("{h:02}")))
                .child(step(1, L::Plus, 60))
                .child(div().text_size(px(16.)).child(":"))
                .child(step(2, L::Minus, -5))
                .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(format!("{m:02}")))
                .child(step(3, L::Plus, 5));
        }

        // the pictures: a click opens one, X takes it out; add from a file or the clipboard, or drop files on the window
        let mut pics = h_flex().flex_wrap().gap(px(8.)).items_center();
        if let Some(dir) = notes::images_dir(self.id) {
            for (i, name) in self.images.iter().enumerate() {
                let path = dir.join(name);
                let open = path.clone();
                pics = pics.child(
                    div()
                        .id(("note-pic", i))
                        .relative()
                        .size(px(84.))
                        .rounded(theme::RADIUS)
                        .overflow_hidden()
                        .border_1()
                        .border_color(p.border)
                        .cursor_pointer()
                        .child(img(path).size_full().object_fit(ObjectFit::Cover))
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&open)))
                        .child(
                            div()
                                .id(("note-pic-x", i))
                                .absolute()
                                .top(px(4.))
                                .right(px(4.))
                                .p(px(2.))
                                .rounded_full()
                                .bg(p.content_bg)
                                .cursor_pointer()
                                .child(Icon::new(L::X).size(px(12.)).text_color(p.text))
                                .on_click(cx.listener(move |me, _, _, cx| {
                                    cx.stop_propagation();
                                    me.remove_picture(i, cx);
                                })),
                        ),
                );
            }
        }
        let can_add = self.images.len() < notes::MAX_IMAGES;
        let pic_buttons = h_flex()
            .gap(px(6.))
            .when(can_add, |d| {
                d.child(pill(("note-pic-add", 0), format!("+ {}", t!("Add pictures")), false).on_click(cx.listener(|me, _, _, cx| me.pick_pictures(cx))))
                    .child(pill(("note-pic-paste", 0), t!("Paste picture").to_string(), false).on_click(cx.listener(|me, _, _, cx| me.paste_picture(cx))))
            })
            .child(div().text_size(px(11.)).text_color(p.text_secondary).child(t!("or drop picture files here")));

        let button = |id: &'static str, text: &'static str, main: bool| {
            div()
                .id(id)
                .px(px(18.))
                .py(px(7.))
                .rounded_full()
                .cursor_pointer()
                .text_size(px(13.))
                .when(main, |d| d.bg(p.accent).text_color(p.accent_text))
                .when(!main, |d| d.bg(p.card_bg).border_1().border_color(p.border).text_color(p.text).hover(|s| s.bg(p.hover)))
                .child(text)
        };
        let content = v_flex()
            .id("note-window")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(18.))
            .gap(px(10.))
            .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(Input::new(&self.title).appearance(false)))
            .child(tools)
            .child(text_box)
            .child(section(L::ListChecks, t!("To do")))
            .child(list)
            .child(section(L::Folder, t!("Folder")))
            .child(folder_row)
            .child(section(L::Bell, t!("Reminder")))
            .child(remind_row)
            .child(section(L::Image, t!("Pictures")))
            .child(pics)
            .child(pic_buttons);
        let foot = h_flex()
            .justify_end()
            .gap(px(8.))
            .px(px(18.))
            .py(px(12.))
            .border_t_1()
            .border_color(p.divider)
            .child(button("note-cancel", t!("Cancel"), false).on_click(cx.listener(|me, _, window, cx| me.close(false, window, cx))))
            .child(button("note-save", t!("Save"), true).on_click(cx.listener(|me, _, window, cx| me.close(true, window, cx))));
        // the title bar: the app's, with the note's title as it is typed
        let typed = self.title.read(cx).value().trim().to_string();
        let name = if typed.is_empty() { t!("New note").to_string() } else { typed };
        // (room for the window's buttons on the right, as the Properties window leaves)
        let bar_w = (f32::from(window.viewport_size().width) - 130.).max(80.);
        let bar = TitleBar::new().h(theme::TITLEBAR_H).bg(p.titlebar_bg).border_color(gpui_kit::transparent_black()).child(
            h_flex()
                .w(px(bar_w))
                .min_w_0()
                .overflow_hidden()
                .gap_2()
                .items_center()
                .text_xs()
                .child(Icon::new(L::StickyNote).size(px(14.)).flex_shrink_0())
                .child(div().flex_1().min_w_0().truncate().child(name)),
        );
        // the note on a card over the window's material, as the file manager's content sits beside its sidebar
        let card = v_flex()
            .flex_1()
            .min_h_0()
            .rounded(theme::RADIUS)
            .bg(p.content_bg)
            .border_1()
            .border_color(p.border)
            .overflow_hidden()
            .child(content)
            .child(foot);
        v_flex()
            .size_full()
            .bg(p.window_bg)
            .text_color(p.text)
            .on_drop(cx.listener(|me, paths: &ExternalPaths, _, cx| me.add_pictures(paths.paths().to_vec(), cx)))
            .child(bar)
            .child(div().flex_1().min_h_0().flex().flex_col().px(px(8.)).pb(px(8.)).child(card))
    }
}
