//! A screenshot to mark up (Islet's annotation): the picture fitted in a window, and on it the pen, the highlighter, arrows, boxes
//! and text, in six colours; Undo; then Copy, Save (over the screenshot's file) or Send (to a device on the network, through the
//! island). The marks are kept in the picture's pixels and put into it with GDI+ (`rf_win::annotate`).

use std::path::PathBuf;

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_win::annotate::Mark;

use super::island::Island;
use crate::t;
use crate::ui::theme::{self, WindowPalette as Palette};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Pen,
    Marker,
    Arrow,
    Box,
    Text,
}

/// The colours (0xRRGGBB): red, yellow, green, blue, white, black.
const COLORS: [u32; 6] = [0xFF3B30, 0xFFCC00, 0x34C759, 0x0A84FF, 0xFFFFFF, 0x1C1C1E];
const BAR_H: f32 = 52.;
/// Window widths (logical px) at which the bar is whole; below `BAR_FULL` Copy and Save lose their words, below `BAR_SMALL` the six
/// colours become one (a click takes the next); `BAR_MIN` is as narrow as the window gets, all buttons still in it.
const BAR_FULL: f32 = 720.;
const BAR_SMALL: f32 = 600.;
const BAR_MIN: f32 = 470.;
const PAD: f32 = 16.;

pub struct ShotWindow {
    island: WeakEntity<Island>,
    path: PathBuf,
    /// The picture's size (px).
    w: f32,
    h: f32,
    tool: Tool,
    color: usize,
    marks: Vec<Mark>,
    drawing: Option<Mark>,
    /// What happened last ("Copied", "Saved").
    said: Option<String>,
    /// Drawing on a PDF's page (the Tools window): Done hands the marks back instead of Copy, Save and Send.
    done: Option<Box<dyn Fn(Vec<Mark>, &mut App)>>,
}

/// Opens a page of a PDF, drawn as the PNG at `path`, to draw on: `done` gets the marks (in the PNG's pixels) when the user is done.
pub fn open_page(path: PathBuf, title: String, marks: Vec<Mark>, done: impl Fn(Vec<Mark>, &mut App) + 'static, cx: &mut App) {
    open_with(WeakEntity::new_invalid(), path, title, marks, Some(Box::new(done)), cx);
}

/// A PNG's width and height from its header.
fn png_size(path: &std::path::Path) -> Option<(u32, u32)> {
    let mut head = [0u8; 24];
    use std::io::Read;
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    (&head[1..4] == b"PNG").then(|| (u32::from_be_bytes([head[16], head[17], head[18], head[19]]), u32::from_be_bytes([head[20], head[21], head[22], head[23]])))
}

pub fn open(island: WeakEntity<Island>, path: PathBuf, cx: &mut App) {
    open_with(island, path, t!("Mark up the screenshot").to_string(), Vec::new(), None, cx);
}

fn open_with(island: WeakEntity<Island>, path: PathBuf, title: String, marks: Vec<Mark>, done: Option<Box<dyn Fn(Vec<Mark>, &mut App)>>, cx: &mut App) {
    let Some((pw, ph)) = png_size(&path) else {
        log::warn!("islet: not a PNG: {}", path.display());
        return;
    };
    // a window that fits the picture, at most most of the screen
    let (sw, sh) = cx.primary_display().map(|d| (f32::from(d.bounds().size.width), f32::from(d.bounds().size.height))).unwrap_or((1280., 800.));
    let scale = ((sw * 0.8 - 2. * PAD) / pw as f32).min((sh * 0.8 - BAR_H - 2. * PAD) / ph as f32).min(1.0);
    let (w, h) = ((pw as f32 * scale + 2. * PAD).max(BAR_FULL), (ph as f32 * scale + BAR_H + 2. * PAD).max(320.));
    let bounds = match cx.primary_display().map(|d| d.bounds()) {
        Some(d) => Bounds::new(point(d.origin.x + (d.size.width - px(w)) / 2., d.origin.y + (d.size.height - px(h)) / 2.), size(px(w), px(h))),
        None => Bounds::new(point(px(100.), px(100.)), size(px(w), px(h))),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some(title.into()), ..Default::default() }),
        window_min_size: Some(size(px(BAR_MIN), px(300.))),
        focus: true,
        show: true,
        ..Default::default()
    };
    let r = crate::ui::open_root_window_now(opts, cx, move |_, cx| {
        cx.new(|_| ShotWindow { island, path, w: pw as f32, h: ph as f32, tool: Tool::Pen, color: 0, marks, drawing: None, said: None, done })
    });
    match r {
        Ok((handle, _)) => crate::ui::raise(handle, cx),
        Err(e) => log::warn!("islet: the mark-up window did not open: {e:#}"),
    }
}

impl ShotWindow {
    /// Where the picture is drawn in the window (x, y, scale).
    fn fit(&self, window: &Window) -> (f32, f32, f32) {
        let vw = f32::from(window.viewport_size().width);
        let vh = f32::from(window.viewport_size().height);
        let s = ((vw - 2. * PAD) / self.w).min((vh - BAR_H - 2. * PAD) / self.h).min(1.0).max(0.05);
        ((vw - self.w * s) / 2., BAR_H + (vh - BAR_H - self.h * s) / 2., s)
    }

    fn argb(&self, alpha: u8) -> u32 {
        ((alpha as u32) << 24) | COLORS[self.color]
    }

    /// Stroke widths in the picture's px: the window's few px, as they look.
    fn width(&self, scale: f32) -> f32 {
        let base = match self.tool {
            Tool::Marker => 18.,
            Tool::Pen => 4.,
            _ => 4.,
        };
        base / scale
    }

    fn at(&self, p: Point<Pixels>, window: &Window) -> (f32, f32) {
        let (x0, y0, s) = self.fit(window);
        (((f32::from(p.x) - x0) / s).clamp(0., self.w), ((f32::from(p.y) - y0) / s).clamp(0., self.h))
    }

    fn down(&mut self, p: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (_, _, s) = self.fit(window);
        let at = self.at(p, window);
        let width = self.width(s);
        self.drawing = match self.tool {
            Tool::Pen => Some(Mark::Line { points: vec![at], color: self.argb(255), width, highlight: false }),
            Tool::Marker => Some(Mark::Line { points: vec![at], color: self.argb(100), width, highlight: true }),
            Tool::Arrow => Some(Mark::Arrow { from: at, to: at, color: self.argb(255), width }),
            Tool::Box => Some(Mark::Box { a: at, b: at, color: self.argb(255), width }),
            Tool::Text => {
                self.ask_text(at, s, window, cx);
                None
            }
        };
        cx.notify();
    }

    fn moved(&mut self, p: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let at = self.at(p, window);
        match &mut self.drawing {
            Some(Mark::Line { points, .. }) => {
                // (a point only when it moved a little: a smooth line, not thousands of points)
                if points.last().is_none_or(|l| (l.0 - at.0).abs() + (l.1 - at.1).abs() > 1.5) {
                    points.push(at);
                }
            }
            Some(Mark::Arrow { to, .. }) => *to = at,
            Some(Mark::Box { b, .. }) => *b = at,
            _ => return,
        }
        cx.notify();
    }

    fn up(&mut self, cx: &mut Context<Self>) {
        if let Some(m) = self.drawing.take() {
            let keep = match &m {
                Mark::Arrow { from, to, .. } => (from.0 - to.0).abs() + (from.1 - to.1).abs() > 4.,
                Mark::Box { a, b, .. } => (a.0 - b.0).abs() > 3. && (a.1 - b.1).abs() > 3.,
                _ => true,
            };
            if keep {
                self.marks.push(m);
                self.said = None;
            }
        }
        cx.notify();
    }

    fn ask_text(&mut self, at: (f32, f32), scale: f32, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let color = self.argb(255);
        let size = 22. / scale;
        crate::ui::prompt::ask_text(
            t!("Text"),
            None,
            String::new(),
            t!("Write the text").to_string(),
            t!("Add"),
            Box::new(move |text, _, cx| {
                let text = text.trim().to_string();
                if !text.is_empty() {
                    let _ = me.update(cx, |w, cx| {
                        w.marks.push(Mark::Text { at, text, color, size });
                        cx.notify();
                    });
                }
            }),
            window,
            cx,
        );
    }

    /// The picture with the marks, as a PNG (off the UI thread), then `then` with it.
    fn rendered(&mut self, cx: &mut Context<Self>, then: impl FnOnce(&mut ShotWindow, Result<Vec<u8>, String>, &mut Context<ShotWindow>) + 'static) {
        let path = self.path.clone();
        let marks = self.marks.clone();
        cx.spawn(async move |this, cx| {
            let out = cx
                .background_executor()
                .spawn(async move {
                    let png = std::fs::read(&path).map_err(|e| e.to_string())?;
                    if marks.is_empty() { Ok(png) } else { rf_win::annotate::render(&png, &marks) }
                })
                .await;
            let _ = this.update(cx, |w, cx| then(w, out, cx));
        })
        .detach();
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        self.rendered(cx, |w, r, cx| {
            match r {
                Ok(png) => {
                    cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(ImageFormat::PNG, png)));
                    w.said = Some(t!("Copied").to_string());
                }
                Err(e) => w.said = Some(format!("{}: {e}", t!("Could not copy"))),
            }
            cx.notify();
        });
    }

    fn save(&mut self, then_send: bool, cx: &mut Context<Self>) {
        self.rendered(cx, move |w, r, cx| {
            match r.and_then(|png| std::fs::write(&w.path, png).map_err(|e| e.to_string())) {
                Ok(()) => {
                    w.said = Some(t!("Saved").to_string());
                    if then_send {
                        let p = w.path.clone();
                        let _ = w.island.update(cx, |me, cx| me.dropped(vec![p], cx));
                    }
                }
                Err(e) => w.said = Some(format!("{}: {e}", t!("Could not save"))),
            }
            cx.notify();
        });
    }
}

/// The marks drawn on the picture as it is shown (`x0`, `y0`, `s`: where and how big).
fn paint(marks: &[Mark], x0: f32, y0: f32, s: f32, window: &mut Window) {
    let hsla = |argb: u32| {
        let a = (argb >> 24) as f32 / 255.;
        let c: Hsla = gpui::rgb(argb & 0xFF_FFFF).into();
        c.opacity(a)
    };
    let pt = |p: (f32, f32)| point(px(x0 + p.0 * s), px(y0 + p.1 * s));
    let line = |pts: &[(f32, f32)], width: f32, color: Hsla, window: &mut Window| {
        if pts.is_empty() {
            return;
        }
        let mut b = gpui::PathBuilder::stroke(px((width * s).max(1.)));
        b.move_to(pt(pts[0]));
        if pts.len() == 1 {
            b.line_to(pt((pts[0].0 + 0.5, pts[0].1)));
        }
        for p in &pts[1..] {
            b.line_to(pt(*p));
        }
        if let Ok(path) = b.build() {
            window.paint_path(path, color);
        }
    };
    let ordered = marks.iter().filter(|m| matches!(m, Mark::Line { highlight: true, .. })).chain(marks.iter().filter(|m| !matches!(m, Mark::Line { highlight: true, .. })));
    for m in ordered {
        match m {
            Mark::Line { points, color, width, .. } => line(points, *width, hsla(*color), window),
            Mark::Arrow { from, to, color, width } => {
                let c = hsla(*color);
                line(&[*from, *to], *width, c, window);
                // the head: two short strokes back from the point
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let len = (dx * dx + dy * dy).sqrt().max(1.);
                let (ux, uy) = (dx / len, dy / len);
                let head = (width * 4.).max(12. / s);
                for side in [-1f32, 1.] {
                    let (hx, hy) = (to.0 - head * (ux * 0.87 - side * uy * 0.5), to.1 - head * (uy * 0.87 + side * ux * 0.5));
                    line(&[*to, (hx, hy)], *width, c, window);
                }
            }
            Mark::Box { a, b, color, width } => {
                line(&[*a, (b.0, a.1), *b, (a.0, b.1), *a], *width, hsla(*color), window);
            }
            Mark::Text { .. } => {}
        }
    }
}

impl Render for ShotWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(window);
        let (x0, y0, s) = self.fit(window);
        let tool_btn = |id: &'static str, icon: L, tool: Tool, tip: String, cx: &mut Context<Self>| {
            let on = self.tool == tool;
            div()
                .id(id)
                .p(px(7.))
                .rounded(theme::RADIUS_SM)
                .cursor_pointer()
                .when(on, |d| d.bg(p.hover))
                .hover(|s| s.bg(p.hover))
                .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                .child(Icon::new(icon).size(px(17.)).text_color(p.text))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |w, _, _, cx| {
                        w.tool = tool;
                        cx.notify();
                    }),
                )
        };
        let vw = f32::from(window.viewport_size().width);
        let words = vw >= BAR_FULL;
        let one_colour = vw < BAR_SMALL;
        let action = |id: &'static str, icon: L, label: String, main: bool, cx: &mut Context<Self>, on: fn(&mut ShotWindow, &mut Context<ShotWindow>)| {
            // without its word (a narrow window) but for Send; the word as a tooltip then
            let words = words || main;
            let tip = label.clone();
            h_flex()
                .id(id)
                .h(px(32.))
                .px(px(if words { 12. } else { 9. }))
                .when(!words, |d| d.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)))
                .gap(px(6.))
                .items_center()
                .rounded(theme::RADIUS)
                .cursor_pointer()
                .text_size(px(13.))
                .when(main, |d| d.bg(p.accent).text_color(gpui::white()))
                .when(!main, |d| d.bg(p.hover).text_color(p.text))
                .hover(|s| s.opacity(0.85))
                .child(Icon::new(icon).size(px(15.)))
                .when(words, |d| d.child(label))
                .on_mouse_down(MouseButton::Left, cx.listener(move |w, _, _, cx| on(w, cx)))
        };
        let mut swatches = h_flex().gap(px(6.)).items_center();
        for (i, c) in COLORS.iter().enumerate() {
            if one_colour && i != self.color {
                continue;
            }
            let on = self.color == i;
            // one colour shown: a click takes the next
            let pick = if one_colour { (i + 1) % COLORS.len() } else { i };
            swatches = swatches.child(
                div()
                    .id(("shot-color", i))
                    .size(px(20.))
                    .rounded_full()
                    .bg(gpui::rgb(*c))
                    .border_2()
                    .border_color(if on { p.accent } else { p.border })
                    .when(one_colour, |d| d.tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(t!("Next colour").to_string()).build(window, cx)))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |w, _, _, cx| {
                            w.color = pick;
                            cx.notify();
                        }),
                    ),
            );
        }
        let bar = h_flex()
            .w_full()
            .h(px(BAR_H))
            .px(px(12.))
            .gap(px(4.))
            .items_center()
            .border_b_1()
            .border_color(p.border)
            .child(tool_btn("shot-pen", L::Pen, Tool::Pen, t!("Pen").to_string(), cx))
            .child(tool_btn("shot-marker", L::Highlighter, Tool::Marker, t!("Highlighter").to_string(), cx))
            .child(tool_btn("shot-arrow", L::MoveUpRight, Tool::Arrow, t!("Arrow").to_string(), cx))
            .child(tool_btn("shot-box", L::Square, Tool::Box, t!("Box").to_string(), cx))
            .child(tool_btn("shot-text", L::Type, Tool::Text, t!("Text").to_string(), cx))
            .child(div().w(px(if one_colour { 4. } else { 10. })))
            .child(swatches)
            .child(div().w(px(if one_colour { 4. } else { 10. })))
            .child(
                div()
                    .id("shot-undo")
                    .p(px(7.))
                    .rounded(theme::RADIUS_SM)
                    .cursor_pointer()
                    .hover(|s| s.bg(p.hover))
                    .child(Icon::new(L::Undo2).size(px(17.)).text_color(if self.marks.is_empty() { p.text_tertiary } else { p.text }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|w, _, _, cx| {
                            w.marks.pop();
                            cx.notify();
                        }),
                    ),
            )
            .child(div().flex_1())
            .when_some(self.said.clone().filter(|_| words), |d, said| d.child(div().text_size(px(12.)).text_color(p.text_secondary).mr(px(6.)).child(said)))
            .when(self.done.is_none(), |d| {
                d.child(action("shot-copy", L::Copy, t!("Copy").to_string(), false, cx, |w, cx| w.copy(cx)))
                    .child(action("shot-save", L::Save, t!("Save").to_string(), false, cx, |w, cx| w.save(false, cx)))
                    .child(action("shot-send", L::Send, t!("Send").to_string(), true, cx, |w, cx| w.save(true, cx)))
            })
            .when(self.done.is_some(), |d| {
                d.child(
                    h_flex()
                        .id("shot-done")
                        .h(px(32.))
                        .px(px(14.))
                        .gap(px(6.))
                        .items_center()
                        .rounded(theme::RADIUS)
                        .cursor_pointer()
                        .text_size(px(13.))
                        .bg(p.accent)
                        .text_color(gpui::white())
                        .hover(|s| s.opacity(0.85))
                        .child(Icon::new(L::Check).size(px(15.)))
                        .child(t!("Done"))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|w, _, window, cx| {
                                if let Some(done) = &w.done {
                                    done(w.marks.clone(), cx);
                                }
                                window.remove_window();
                            }),
                        ),
                )
            });
        // the texts: on the picture, as they will be
        let texts = self.marks.iter().filter_map(|m| match m {
            Mark::Text { at, text, color, size } => Some(
                div()
                    .absolute()
                    .left(px(x0 + at.0 * s))
                    .top(px(y0 + at.1 * s))
                    .text_size(px(size * s))
                    .font_weight(FontWeight::BOLD)
                    .text_color(gpui::rgb(color & 0xFF_FFFF))
                    .whitespace_nowrap()
                    .child(text.clone()),
            ),
            _ => None,
        });
        let mut all = self.marks.clone();
        all.extend(self.drawing.clone());
        div()
            .size_full()
            .relative()
            .bg(p.window_bg)
            .text_color(p.text)
            .child(bar)
            .child(img(self.path.clone()).absolute().left(px(x0)).top(px(y0)).w(px(self.w * s)).h(px(self.h * s)))
            .child(gpui::canvas(|_, _, _| (), move |_, _, window: &mut Window, _| paint(&all, x0, y0, s, window)).absolute().left_0().top_0().size_full())
            .children(texts)
            .child(
                div()
                    .absolute()
                    .left(px(x0))
                    .top(px(y0))
                    .w(px(self.w * s))
                    .h(px(self.h * s))
                    .cursor_crosshair()
                    .on_mouse_down(MouseButton::Left, cx.listener(|w, e: &MouseDownEvent, window, cx| w.down(e.position, window, cx)))
                    .on_mouse_move(cx.listener(|w, e: &MouseMoveEvent, window, cx| {
                        if e.pressed_button == Some(MouseButton::Left) {
                            w.moved(e.position, window, cx);
                        }
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|w, _, _, cx| w.up(cx)))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(|w, _, _, cx| w.up(cx))),
            )
    }
}
