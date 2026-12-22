//! Standalone `--snip` capture overlay for Islet Next (`islet.exe --snip --snip-out=<file>`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_core::desktop::geom::Rect;
use rf_win::desktop::monitors::MonitorInfo;
use rf_win::snip::capture::Captured;
use rf_win::snip::clip::{SystemClipboard, write as clip_write};
use rf_win::snip::encode::Formats;
use rf_win::snip::escape::EscapeGrab;
use rf_win::snip::frame::{Frame, Part, crop_parts};
use rf_win::snip::geom::{self, Monitor, Pt};
use rf_win::snip::model::{self, Model, Mode, Outcome};

use rf_islet::host::SNIP_ARG as ARG;

const TOOLBAR_W: f32 = 340.0;
const TOOLBAR_H: f32 = 48.0;
const TOOLBAR_TOP: f32 = 20.0;
const CAPTURE_MAX_MS: u64 = 10_000;
const DIM: f32 = 0.5;

pub fn is_arg(first: Option<&str>) -> bool {
    first == Some(ARG)
}

use rf_islet::host::snip_output as out_file;

static CAPTURING: AtomicBool = AtomicBool::new(false);
static WORKING: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone)]
struct Source {
    rect: Rect,
    width: u32,
    height: u32,
    image: Arc<RenderImage>,
}

impl Source {
    fn from_frame(rect: Rect, f: Frame) -> Option<Self> {
        let (width, height) = (f.width, f.height);
        let buf = image::RgbaImage::from_raw(width, height, f.bgra)?;
        Some(Self { rect, width, height, image: Arc::new(RenderImage::new(vec![image::Frame::new(buf)])) })
    }

    fn part(&self) -> Part<'_> {
        Part { rect: self.rect, width: self.width, height: self.height, bgra: self.image.as_bytes(0).unwrap_or(&[]) }
    }
}

struct State {
    model: Model,
    sources: Vec<Source>,
}

struct Session {
    state: Entity<State>,
    overlays: Vec<WindowHandle<OverlayView>>,
    toolbar: Option<WindowHandle<ToolbarView>>,
    _tasks: Vec<Task<()>>,
    _escape: Option<EscapeGrab>,
}

impl Global for Session {}

fn scale_of(m: &Monitor) -> f32 {
    if m.scale.is_finite() && m.scale > 0.0 { m.scale } else { 1.0 }
}

fn logical_bounds(rect: Rect, scale: f32) -> (f32, f32, f32, f32) {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    (rect.left as f32 / s, rect.top as f32 / s, rect.width() as f32 / s, rect.height() as f32 / s)
}

fn is_same_display(logical: (f32, f32, f32, f32), m: &MonitorInfo) -> bool {
    let s = m.dpi as f32 / 96.0;
    let (x, y, w, h) = logical_bounds(m.rect, s);
    (logical.0 - x).abs() < 1.5 && (logical.1 - y).abs() < 1.5 && (logical.2 - w).abs() < 1.5 && (logical.3 - h).abs() < 1.5
}

fn display_of(m: &Monitor, infos: &[MonitorInfo], cx: &App) -> Option<DisplayId> {
    let info = infos.iter().find(|i| i.rect == m.rect)?;
    cx.displays()
        .into_iter()
        .find(|d| {
            let b = d.bounds();
            is_same_display((f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height)), info)
        })
        .map(|d| d.id())
}

fn hidden_popup(x: f32, y: f32, w: f32, h: f32, display: Option<DisplayId>, background: WindowBackgroundAppearance) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(x), px(y)), size(px(w), px(h))))),
        display_id: display,
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: background,
        ..Default::default()
    }
}

fn toolbar_rect(m: &Monitor) -> Rect {
    let s = scale_of(m);
    let (dw, dh) = ((TOOLBAR_W * s).round() as i32, (TOOLBAR_H * s).round() as i32);
    let left = m.rect.left + (m.rect.width() - dw) / 2;
    let top = m.rect.top + (TOOLBAR_TOP * s).round() as i32;
    Rect::new(left, top, left + dw, top + dh)
}

fn dim_strips(w: f32, h: f32, hole: Option<(f32, f32, f32, f32)>) -> Vec<(f32, f32, f32, f32)> {
    let Some((hx, hy, hw, hh)) = hole.and_then(|r| clip_to(r, w, h)) else {
        return vec![(0.0, 0.0, w, h)];
    };
    let mut v = Vec::with_capacity(4);
    if hy > 0.0 {
        v.push((0.0, 0.0, w, hy));
    }
    if hy + hh < h {
        v.push((0.0, hy + hh, w, h - (hy + hh)));
    }
    if hx > 0.0 {
        v.push((0.0, hy, hx, hh));
    }
    if hx + hw < w {
        v.push((hx + hw, hy, w - (hx + hw), hh));
    }
    v
}

fn clip_to(hole: (f32, f32, f32, f32), w: f32, h: f32) -> Option<(f32, f32, f32, f32)> {
    let (l, t) = (hole.0.max(0.0), hole.1.max(0.0));
    let (r, b) = ((hole.0 + hole.2).min(w), (hole.1 + hole.3).min(h));
    (r > l && b > t).then_some((l, t, r - l, b - t))
}

struct OverlayView {
    ix: usize,
    state: Entity<State>,
    image: Arc<RenderImage>,
    last: Option<Pt>,
    _sub: Subscription,
}

impl OverlayView {
    fn new(ix: usize, state: Entity<State>, image: Arc<RenderImage>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&state, |_, _, cx| cx.notify());
        Self { ix, state, image, last: None, _sub: sub }
    }

    fn release_picture(&mut self, window: &mut Window) {
        let _ = window.drop_image(self.image.clone());
    }

    fn to_screen(&self, pos: Point<Pixels>, cx: &App) -> Pt {
        let m = self.state.read(cx).model.monitors()[self.ix];
        geom::to_screen(&m, (f32::from(pos.x), f32::from(pos.y)))
    }

    fn moved(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let p = self.to_screen(pos, cx);
        if self.last == Some(p) {
            return;
        }
        self.last = Some(p);
        self.state.update(cx, |s, cx| {
            s.model.pointer_moved(p);
            cx.notify();
        });
    }

    fn pressed(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let p = self.to_screen(pos, cx);
        self.last = Some(p);
        self.state.update(cx, |s, cx| {
            s.model.press(p);
            cx.notify();
        });
    }

    fn released(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let p = self.to_screen(pos, cx);
        self.last = Some(p);
        let outcome = self.state.update(cx, |s, cx| {
            let o = s.model.release(p);
            cx.notify();
            o
        });
        match outcome {
            Outcome::Take(region) => cx.defer(move |cx| take(region, cx)),
            Outcome::Cancel => cx.defer(cancel),
            Outcome::Pending => {}
        }
    }

    fn cancelled(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |s, _| s.model.cancel());
        cx.defer(cancel);
    }
}

impl Render for OverlayView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let (m, target, limit, mode) = {
            let st = self.state.read(cx);
            (st.model.monitors()[self.ix], st.model.highlight(), st.model.limit(), st.model.mode())
        };
        let hole = target.map(|r| geom::to_local(&m, r));
        let dim: Hsla = hsla(0.0, 0.0, 0.0, DIM);
        let accent: Hsla = rgb(rf_win::accent::color()).into();

        let mut root = div()
            .id(("snip-overlay", self.ix))
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(black())
            .cursor_crosshair()
            .child(img(self.image.clone()).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Fill));
        for (x, y, sw, sh) in dim_strips(w, h, hole) {
            root = root.child(div().absolute().left(px(x)).top(px(y)).w(px(sw)).h(px(sh)).bg(dim));
        }
        if let Some((x, y, hw, hh)) = hole.and_then(|r| clip_to(r, w, h)) {
            let outline = div().absolute().left(px(x)).top(px(y)).w(px(hw)).h(px(hh)).border_color(accent);
            root = root.child(if mode == Mode::Window { outline.border_4() } else { outline.border_1() });
        }
        if let Some(r) = target {
            let text = format!("{} × {}", r.width(), r.height());
            let lw_logical = text.chars().count() as f32 * 7.6 + 22.0;
            let lw = (lw_logical * m.scale).round() as i32;
            let lh = (26.0 * m.scale).round() as i32;
            let at = model::label_place(r, (lw, lh), &limit);
            if self.state.read(cx).model.monitors().get(self.ix).is_some_and(|mm| mm.rect.contains(at.0, at.1)) {
                let (lx, ly, ..) = geom::to_local(&m, Rect::new(at.0, at.1, at.0 + 1, at.1 + 1));
                root = root.child(
                    div()
                        .absolute()
                        .left(px(lx))
                        .top(px(ly))
                        .h(px(26.0))
                        .w(px(lw_logical))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .bg(hsla(0.0, 0.0, 0.0, 0.78))
                        .text_color(hsla(0.0, 0.0, 1.0, 0.95))
                        .text_size(px(12.5))
                        .child(text),
                );
            }
        }
        root.on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| this.moved(ev.position, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _, cx| this.pressed(ev.position, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _: &MouseDownEvent, _, cx| this.cancelled(cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, ev: &MouseUpEvent, _, cx| this.released(ev.position, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, ev: &MouseUpEvent, _, cx| this.released(ev.position, cx)))
    }
}

struct ToolbarView {
    state: Entity<State>,
    _sub: Subscription,
}

impl ToolbarView {
    fn new(state: Entity<State>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&state, |_, _, cx| cx.notify());
        Self { state, _sub: sub }
    }
}

impl Render for ToolbarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.state.read(cx).model.mode();
        let accent: Hsla = rgb(rf_win::accent::color()).into();
        let fill: Hsla = hsla(0.0, 0.0, 0.11, 0.92);
        let hover: Hsla = hsla(0.0, 0.0, 1.0, 0.10);
        let modes = [
            (Mode::Region, L::Crop, rf_islet::t!("Region")),
            (Mode::Window, L::AppWindow, rf_islet::t!("Window")),
            (Mode::Screen, L::Monitor, rf_islet::t!("Full screen")),
        ];
        let mut bar = h_flex()
            .id("snip-toolbar")
            .size_full()
            .rounded(px(12.))
            .bg(fill)
            .border_1()
            .border_color(hsla(0.0, 0.0, 1.0, 0.14))
            .px(px(6.))
            .gap(px(4.))
            .items_center()
            .text_color(hsla(0.0, 0.0, 1.0, 0.94))
            .text_size(px(12.5));
        for (i, (mode, icon, label)) in modes.into_iter().enumerate() {
            let on = mode == current;
            bar = bar.child(
                h_flex()
                    .id(("snip-mode", i))
                    .h(px(34.))
                    .px(px(10.))
                    .gap(px(6.))
                    .items_center()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(accent))
                    .when(!on, |d| d.hover(move |s| s.bg(hover)))
                    .child(Icon::new(icon).size(px(15.)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.update(cx, |s, cx| {
                            s.model.set_mode(mode);
                            cx.notify();
                        });
                    })),
            );
        }
        bar.child(div().w(px(1.)).h(px(20.)).mx(px(2.)).bg(hsla(0.0, 0.0, 1.0, 0.16))).child(
            h_flex()
                .id("snip-close")
                .size(px(34.))
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(Icon::new(L::X).size(px(15.)))
                .on_click(cx.listener(|_, _, _, cx| cx.defer(cancel))),
        )
    }
}

fn ended(cx: &mut App) {
    if !CAPTURING.load(Ordering::Relaxed) && WORKING.load(Ordering::Relaxed) == 0 && !cx.has_global::<Session>() {
        cx.quit();
    }
}

pub fn run_standalone(cx: &mut App) {
    CAPTURING.store(true, Ordering::Relaxed);
    let (tx, rx) = futures::channel::oneshot::channel();
    if std::thread::Builder::new()
        .name("islet-snip-capture".into())
        .spawn(move || {
            let _ = tx.send(rf_win::snip::capture::capture_all());
        })
        .is_err()
    {
        CAPTURING.store(false, Ordering::Relaxed);
        cx.quit();
        return;
    }
    cx.spawn(async move |cx| {
        let timer = cx.background_executor().timer(Duration::from_millis(CAPTURE_MAX_MS));
        let res = match futures::future::select(rx, timer).await {
            futures::future::Either::Left((r, _)) => Some(r),
            futures::future::Either::Right(_) => None,
        };
        cx.update(|cx| {
            CAPTURING.store(false, Ordering::Relaxed);
            if let Some(Ok(Ok(captured))) = res {
                begin(captured, cx);
            } else {
                log::warn!("islet-next snip: capture failed or timed out");
                ended(cx);
            }
        });
    })
    .detach();
}

fn begin(captured: Captured, cx: &mut App) {
    let Captured { shot, monitors, windows, .. } = captured;
    let mut sources = Vec::with_capacity(shot.parts.len());
    for (rect, f) in shot.parts {
        let Some(source) = Source::from_frame(rect, f) else {
            return ended(cx);
        };
        sources.push(source);
    }
    if sources.len() != monitors.len() {
        return ended(cx);
    }
    let infos = rf_win::desktop::monitors::list();
    let on = rf_win::snip::place::cursor().and_then(|p| geom::nearest_monitor(p, &monitors)).unwrap_or(0);
    let state = cx.new(|_| State { model: Model::new(monitors.clone(), windows), sources: sources.clone() });

    let mut overlays = Vec::new();
    let mut placed: Vec<(isize, Rect)> = Vec::new();
    for (i, m) in monitors.iter().enumerate() {
        let (x, y, w, h) = logical_bounds(m.rect, m.scale);
        let opts = hidden_popup(x, y, w, h, display_of(m, &infos, cx), WindowBackgroundAppearance::Opaque);
        let (st, image) = (state.clone(), sources[i].image.clone());
        if let Ok(h) = cx.open_window_sync(opts, move |_, cx| cx.new(|cx| OverlayView::new(i, st, image, cx)))
            && let Ok(hwnd) = h.update(cx, |_, window, _| rf_islet::ui::hwnd_of(window))
        {
            placed.push((hwnd, m.rect));
            overlays.push(h);
        }
    }
    if overlays.is_empty() {
        return ended(cx);
    }
    drop(sources);

    let bar = toolbar_rect(&monitors[on]);
    let (bx, by, bw, bh) = logical_bounds(bar, monitors[on].scale);
    let toolbar_info = cx
        .open_window_sync(hidden_popup(bx, by, bw, bh, display_of(&monitors[on], &infos, cx), WindowBackgroundAppearance::Transparent), {
            let st = state.clone();
            move |_, cx| cx.new(|cx| ToolbarView::new(st, cx))
        })
        .ok()
        .and_then(|h| h.update(cx, |_, window, _| rf_islet::ui::hwnd_of(window)).ok().map(|hwnd| (hwnd, h)));
    let toolbar = toolbar_info.as_ref().map(|(_, h)| *h);
    let toolbar_hwnd = toolbar_info.map(|(hwnd, _)| hwnd);

    let grab = EscapeGrab::start();
    let esc = cx.spawn(async move |cx| {
        let mut prev_esc = false;
        loop {
            cx.background_executor().timer(Duration::from_millis(30)).await;
            let keep = cx.update(|cx| {
                if !cx.has_global::<Session>() {
                    return false;
                }
                let down = rf_win::snip::place::escape_down();
                let pressed = if rf_win::snip::escape::active() {
                    rf_win::snip::escape::take_pressed()
                } else {
                    let edge = down && !prev_esc;
                    prev_esc = down;
                    edge
                };
                if pressed {
                    cancel(cx);
                    return false;
                }
                true
            });
            if !keep {
                break;
            }
        }
    });
    cx.set_global(Session { state, overlays, toolbar, _tasks: vec![esc], _escape: grab });

    cx.spawn(async move |cx| {
        let mut shown = 0usize;
        for (hwnd, rect) in placed {
            if rf_win::snip::place::prepare(hwnd).is_ok() && rf_win::snip::place::place(hwnd, rect) {
                shown += 1;
            }
        }
        if shown == 0 {
            cx.update(|cx| {
                close_session(cx);
                ended(cx);
            });
            return;
        }
        if let Some(hwnd) = toolbar_hwnd {
            rf_win::snip::place::prepare_small(hwnd);
            rf_win::snip::place::place_small(hwnd, bar);
        }
    })
    .detach();
}

fn close_session(cx: &mut App) -> Option<Session> {
    if !cx.has_global::<Session>() {
        return None;
    }
    let s = cx.remove_global::<Session>();
    for h in &s.overlays {
        let _ = h.update(cx, |v, window, _| {
            v.release_picture(window);
            window.remove_window();
        });
    }
    if let Some(h) = &s.toolbar {
        let _ = h.update(cx, |_, window, _| window.remove_window());
    }
    Some(s)
}

fn cancel(cx: &mut App) {
    if close_session(cx).is_some() {
        ended(cx);
    }
}

fn take(region: Rect, cx: &mut App) {
    let Some(session) = close_session(cx) else { return };
    let sources = session.state.read(cx).sources.clone();
    drop(session);
    WORKING.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    if std::thread::Builder::new()
        .name("islet-snip-save".into())
        .spawn(move || {
            let parts: Vec<Part<'_>> = sources.iter().map(Source::part).collect();
            if rf_islet::screenshot::pipe_requested(out_file().as_deref()) {
                rf_islet::screenshot::pipe_selection(&parts, region);
            } else if let Some(frame) = crop_parts(&parts, region) {
                let formats = Formats::of(&frame);
                drop(frame);
                if let Ok(mut clip) = SystemClipboard::new() {
                    let _ = clip_write(&mut clip, &formats);
                }
                if !formats.png.is_empty()
                    && let Some(dir) = rf_win::snip::save::screenshots_dir()
                {
                    let _ = std::fs::create_dir_all(&dir);
                    let t = rf_win::snip::save::local_time();
                    let name = format!("Screenshot {:04}-{:02}-{:02} {:02}.{:02}.{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second);
                    if let Some(path) = (1..100).map(|n| dir.join(if n == 1 { format!("{name}.png") } else { format!("{name} ({n}).png") })).find(|p| !p.exists())
                        && std::fs::write(&path, &formats.png).is_ok()
                        && let Some(out) = out_file()
                    {
                        let _ = std::fs::write(&out, path.to_string_lossy().as_bytes());
                    }
                }
            }
            drop(sources);
            let _ = tx.send(());
        })
        .is_err()
    {
        WORKING.fetch_sub(1, Ordering::Relaxed);
        ended(cx);
        return;
    }
    cx.spawn(async move |cx| {
        let _ = rx.await;
        cx.update(|cx| {
            WORKING.fetch_sub(1, Ordering::Relaxed);
            ended(cx);
        });
    })
    .detach();
}
