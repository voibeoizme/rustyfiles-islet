//! The part of the screen to record: the island's monitor dimmed, a rectangle dragged on it. A click without dragging takes the whole
//! monitor; Escape or a right click gives up. A window of its own over the monitor, on top, that never takes the foreground (like the
//! island), so Escape is read from the keyboard's state.

use std::time::Duration;

use gpui_kit::*;
use rf_win::dock::island;
use rf_win::dock::layout::Rect;

use crate::t;

type Done = Box<dyn FnOnce(Option<Rect>, &mut App)>;

pub(super) struct Picker {
    /// The monitor (device px) and device px per logical px.
    mon: Rect,
    dev: f32,
    from: Option<Point<Pixels>>,
    to: Option<Point<Pixels>>,
    done: Option<Done>,
    hwnd: isize,
}

/// Opens the picker over `mon`; `done` gets the rectangle (device px of the virtual screen), `None` when it was given up.
pub(super) fn open(mon: Rect, dev: f32, done: impl FnOnce(Option<Rect>, &mut App) + 'static, cx: &mut App) {
    let w = (mon.right - mon.left) as f32 / dev;
    let h = (mon.bottom - mon.top) as f32 / dev;
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(mon.left as f32 / dev), px(mon.top as f32 / dev)), size(px(w), px(h))))),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let done: Done = Box::new(done);
    let made = cx.open_window(opts, move |window, cx| {
        let hwnd = crate::look::window::hwnd_of(window);
        cx.new(|_| Picker { mon, dev, from: None, to: None, done: Some(done), hwnd })
    });
    let Ok(handle) = made else {
        log::warn!("islet: the picker did not open");
        return;
    };
    let hwnd = handle.update(cx, |p, _, _| p.hwnd).unwrap_or(0);
    let _ = island::make_island(hwnd);
    island::place(hwnd, mon);
    island::set_visible(hwnd, true);
    // Escape (read from the keyboard: the window never has the focus)
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(30)).await;
            let alive = handle.update(cx, |p, window, cx| {
                if rf_win::snip::place::escape_down() {
                    p.finish(None, window, cx);
                    return false;
                }
                true
            });
            if !matches!(alive, Ok(true)) {
                break;
            }
        }
    })
    .detach();
}

impl Picker {
    fn finish(&mut self, rect: Option<Rect>, window: &mut Window, cx: &mut App) {
        if let Some(done) = self.done.take() {
            island::set_visible(self.hwnd, false);
            window.remove_window();
            done(rect, cx);
        }
    }

    /// The rectangle dragged, in logical px of the window.
    fn dragged(&self) -> Option<(f32, f32, f32, f32)> {
        let (a, b) = (self.from?, self.to?);
        let (x0, y0, x1, y1) = (f32::from(a.x), f32::from(a.y), f32::from(b.x), f32::from(b.y));
        Some((x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()))
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vw = f32::from(window.viewport_size().width);
        let vh = f32::from(window.viewport_size().height);
        let dim = gpui::black().opacity(0.45);
        let mut root = div()
            .size_full()
            .relative()
            .cursor_crosshair()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|p, e: &MouseDownEvent, _, cx| {
                    p.from = Some(e.position);
                    p.to = Some(e.position);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|p, e: &MouseMoveEvent, _, cx| {
                if p.from.is_some() && e.pressed_button == Some(MouseButton::Left) {
                    p.to = Some(e.position);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|p, e: &MouseUpEvent, window, cx| {
                    p.to = Some(e.position);
                    let rect = match p.dragged() {
                        // a click: the whole monitor
                        Some((_, _, w, h)) if w < 8. && h < 8. => p.mon,
                        Some((x, y, w, h)) => Rect {
                            left: p.mon.left + (x * p.dev).round() as i32,
                            top: p.mon.top + (y * p.dev).round() as i32,
                            right: p.mon.left + ((x + w) * p.dev).round() as i32,
                            bottom: p.mon.top + ((y + h) * p.dev).round() as i32,
                        },
                        None => return,
                    };
                    p.finish(Some(rect), window, cx);
                }),
            )
            .on_mouse_down(MouseButton::Right, cx.listener(|p, _, window, cx| p.finish(None, window, cx)));
        match self.dragged() {
            Some((x, y, w, h)) if w >= 1. || h >= 1. => {
                // dimmed all round the rectangle, which stays clear
                root = root
                    .child(div().absolute().left_0().top_0().w(px(vw)).h(px(y)).bg(dim))
                    .child(div().absolute().left_0().top(px(y + h)).w(px(vw)).h(px((vh - y - h).max(0.))).bg(dim))
                    .child(div().absolute().left_0().top(px(y)).w(px(x)).h(px(h)).bg(dim))
                    .child(div().absolute().left(px(x + w)).top(px(y)).w(px((vw - x - w).max(0.))).h(px(h)).bg(dim))
                    .child(div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).border_2().border_color(gpui::white()))
                    .child(
                        div()
                            .absolute()
                            .left(px(x))
                            .top(px((y - 26.).max(4.)))
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(gpui::black().opacity(0.7))
                            .text_size(px(12.))
                            .text_color(gpui::white())
                            .child(format!("{} × {}", (w * self.dev).round() as i32, (h * self.dev).round() as i32)),
                    );
            }
            _ => {
                root = root.bg(dim).child(
                    div().absolute().left_0().top(px(vh / 2. - 20.)).w(px(vw)).flex().justify_center().child(
                        div()
                            .px(px(16.))
                            .py(px(8.))
                            .rounded(px(12.))
                            .bg(gpui::black().opacity(0.7))
                            .text_size(px(14.))
                            .text_color(gpui::white())
                            .child(t!("Drag to choose the part to record · click for the whole screen · Esc to cancel").to_string()),
                    ),
                );
            }
        }
        root
    }
}
