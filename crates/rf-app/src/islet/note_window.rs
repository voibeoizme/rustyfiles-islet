//! A note in a window of its own (Islet's note editor): a title, the text, the things to do (ticked or not), Cancel and Save. Opened
//! from the island's Notes tab; an ordinary window (it can be moved, sized and minimised), so the island goes back to its pill while
//! the note is written. The note lives in the island's notebook: Save (or closing the window) writes it there and to disk.

use gpui_kit::assets::IconName as L;
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::island::Island;
use super::notes::{Check, Note};
use crate::t;
use crate::theme::{self, Palette};

pub(super) struct NoteWindow {
    island: WeakEntity<Island>,
    id: u64,
    title: Entity<InputState>,
    body: Entity<TextareaState>,
    checks: Vec<(bool, Entity<InputState>)>,
    adding: Entity<InputState>,
    /// Cancel was chosen: closing writes nothing.
    cancelled: bool,
    _subs: Vec<Subscription>,
}

/// Opens note `id` (`note`: what it holds now; `None` for a new one) in a window of its own.
pub(super) fn open(island: WeakEntity<Island>, id: u64, note: Option<Note>, cx: &mut App) -> Option<AnyWindowHandle> {
    let bounds = match cx.primary_display().map(|d| d.bounds()) {
        Some(d) => {
            let (w, h) = (px(460.), px(560.));
            Bounds::new(point(d.origin.x + (d.size.width - w) / 2., d.origin.y + (d.size.height - h) / 2.), size(w, h))
        }
        None => Bounds::new(point(px(120.), px(120.)), size(px(460.), px(560.))),
    };
    let name = note.as_ref().and_then(|n| n.title(40)).unwrap_or_else(|| t!("New note").to_string());
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some(name.into()), ..Default::default() }),
        window_min_size: Some(size(px(340.), px(360.))),
        focus: true,
        show: true,
        ..Default::default()
    };
    match gpui_kit::open_window(opts, cx, move |window, cx| cx.new(|cx| NoteWindow::new(island, id, note, window, cx))) {
        Ok((handle, _)) => Some(handle),
        Err(e) => {
            log::warn!("islet: cannot open the note window: {e:#}");
            None
        }
    }
}

impl NoteWindow {
    fn new(island: WeakEntity<Island>, id: u64, note: Option<Note>, window: &mut Window, cx: &mut Context<Self>) -> NoteWindow {
        let note = note.unwrap_or(Note { id, title: String::new(), text: String::new(), checklist: Vec::new(), changed_ms: 0 });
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
        let mut me = NoteWindow { island, id, title, body, checks: Vec::new(), adding, cancelled: false, _subs: subs };
        for c in &note.checklist {
            me.push_check(c.done, &c.text, window, cx);
        }
        // the window's close button keeps what was written (Cancel does not)
        let handle = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            let _ = handle.update(cx, |me, cx| {
                if !me.cancelled {
                    me.save(cx);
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
        if text.trim().is_empty() || self.checks.len() >= super::notes::MAX_CHECKS {
            return;
        }
        self.push_check(false, &text, window, cx);
        self.adding.update(cx, |st, cx| st.set_value("", window, cx));
        cx.notify();
    }

    /// Writes the note into the island's notebook (and to disk).
    fn save(&mut self, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().to_string();
        let text = self.body.read(cx).value().to_string();
        let checks: Vec<Check> = self.checks.iter().map(|(done, st)| Check { text: st.read(cx).value().to_string(), done: *done }).collect();
        let id = self.id;
        let _ = self.island.update(cx, |me, cx| me.note_from_window(id, &title, &text, &checks, cx));
    }

    fn close(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        if keep {
            self.save(cx);
        }
        self.cancelled = true;
        let _ = self.island.update(cx, |me, _| me.note_window_closed(self.id));
        window.remove_window();
    }
}

impl Render for NoteWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(window);
        let section = |icon: L, text: &'static str| {
            h_flex().gap(px(8.)).items_center().pt(px(6.)).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(Icon::new(icon).size(px(16.))).child(text)
        };
        let field = || div().w_full().rounded(theme::RADIUS).bg(p.card_bg).border_1().border_color(p.border);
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
            .child(field().h(px(200.)).p(px(10.)).text_size(px(14.)).child(Textarea::new(&self.body).h_full().appearance(false)))
            .child(section(L::ListChecks, t!("To do")))
            .child(list);
        let foot = h_flex()
            .justify_end()
            .gap(px(8.))
            .px(px(18.))
            .py(px(12.))
            .border_t_1()
            .border_color(p.divider)
            .child(button("note-cancel", t!("Cancel"), false).on_click(cx.listener(|me, _, window, cx| me.close(false, window, cx))))
            .child(button("note-save", t!("Save"), true).on_click(cx.listener(|me, _, window, cx| me.close(true, window, cx))));
        v_flex().size_full().bg(p.content_bg).text_color(p.text).child(content).child(foot)
    }
}
