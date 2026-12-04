//! The island itself (stage 1): one window at the top of the screen, made exactly like a Dock island (a GPUI pop-up with a transparent
//! background that `rf_win::dock::island::make_island` makes always on top, never activated and without a taskbar button), with the
//! Dock's own glass behind it (`dock::backdrop::IslandGlass`, the HyperGlass engine; only its corner radius is the island's).
//!
//! The window does not change size while the island moves: it is as big as the open card, and the glass's SHAPE and the window's REGION
//! (`rf_win::dock::hit`) follow the island, so everything around it lets the pointer through. A click opens the card and closes it again;
//! a drag moves the island along the top of the screen and it snaps back to the middle when let go near it. A full-screen program on the
//! island's monitor hides it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::*;
use gpui_kit::component::v_flex;
use rf_win::dock::layout::Rect;
use rf_win::dock::{MonitorInfo, hit, island};

use super::control::{self, Command};
use super::settings::{IsletScreen, IsletSettings};
use super::shape;
use crate::dock::backdrop::{self, IslandGlass};
use crate::dock::look::Palette;
use crate::settings::Settings;
use crate::t;

/// After this long with the pointer away from the open card, it closes by itself.
const CLOSE_AWAY_MS: u64 = 2500;

/// A press on the island, followed until the button is let go (the pointer is read from the system, so a drag that leaves the window
/// is still followed while the window itself moves under it).
#[derive(Clone, Copy, Debug)]
struct Press {
    /// The pointer when it went down (device px).
    x: i32,
    /// The island's offset from the middle of the monitor then (device px).
    offset: i32,
    dragging: bool,
}

pub struct Island {
    glass: Rc<RefCell<IslandGlass>>,
    hwnd: isize,
    mon: MonitorInfo,
    /// Device px per logical px on the island's monitor.
    dev: f32,
    /// Settings › Islet › Size as a factor.
    k: f32,
    speed: u8,
    /// The island's offset from the middle of the monitor (device px), moved by a drag.
    offset: i32,
    /// The move between the pill (0) and the card (1): from, to, start (`backdrop::now_ms`).
    from: f32,
    to: f32,
    since: u64,
    press: Option<Press>,
    /// The pointer left the open card at this time (closes it after `CLOSE_AWAY_MS`).
    away_since: Option<u64>,
    hidden: bool,
    time: String,
    date: String,
    /// What the window's region was last made of (sent only when it changes).
    region: Option<Vec<hit::Part>>,
}

impl Island {
    fn duration(&self) -> u64 {
        if crate::settings::animations() { shape::duration_ms(self.speed) } else { 0 }
    }

    /// How open the island is now, and whether it is still moving.
    fn openness(&self, now: u64) -> (f32, bool) {
        let d = self.duration();
        let el = now.saturating_sub(self.since);
        (shape::openness(self.from, self.to, el, d), !shape::settled(el, d))
    }

    fn open(&self) -> bool {
        self.to > 0.5
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        let target = if open { 1.0 } else { 0.0 };
        if self.to == target {
            return;
        }
        let now = backdrop::now_ms();
        // from wherever it is now, so a click in the middle of a move turns it around without a jump
        self.from = self.openness(now).0.clamp(0.0, 1.0);
        self.to = target;
        self.since = now;
        self.away_since = None;
        cx.notify();
    }

    /// The window's rectangle on the screen (device px).
    fn window_rect(&self) -> Rect {
        let (w, h) = shape::window_size(self.k);
        let (w, h) = ((w * self.dev).round() as i32, (h * self.dev).round() as i32);
        let left = shape::window_left(self.mon.rect.left, self.mon.rect.right, w, self.offset);
        Rect::from_xywh(left, self.mon.rect.top, w, h)
    }

    /// The open card on the screen (device px), to tell whether the pointer is on it.
    fn card_on_screen(&self, now: u64) -> Rect {
        let f = shape::frame(self.openness(now).0, self.k);
        let g = shape::glass_in_window(f, self.k);
        let w = self.window_rect();
        let d = self.dev;
        Rect::from_xywh(w.left + (g[0] * d) as i32, w.top + (g[1] * d) as i32, (g[2] * d) as i32, (g[3] * d) as i32)
    }

    fn place(&mut self) {
        self.region = None;
        island::place(self.hwnd, self.window_rect());
    }

    fn on_press(&mut self, cx: &mut Context<Self>) {
        let Some((x, _, _)) = rf_win::dock::zoomwatch::pointer() else { return };
        self.press = Some(Press { x, offset: self.offset, dragging: false });
        // follow the pointer until the button is let go
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(12)).await;
                let go_on = this.update(cx, |me, cx| me.follow_press(cx)).unwrap_or(false);
                if !go_on {
                    break;
                }
            }
        })
        .detach();
    }

    /// One look at the pointer during a press. False when the press is over.
    fn follow_press(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(mut press) = self.press else { return false };
        let Some((x, _, down)) = rf_win::dock::zoomwatch::pointer() else {
            self.press = None;
            return false;
        };
        let dx = x - press.x;
        if !press.dragging && (dx.abs() as f32) > shape::DRAG_START * self.dev {
            press.dragging = true;
        }
        if down {
            if press.dragging {
                let w = self.window_rect().width();
                let offset = shape::clamp_offset(press.offset + dx, self.mon.rect.width(), w);
                if offset != self.offset {
                    self.offset = offset;
                    self.place();
                }
            }
            self.press = Some(press);
            return true;
        }
        self.press = None;
        if press.dragging {
            let snapped = shape::snapped(self.offset, self.dev);
            if snapped != self.offset {
                self.offset = snapped;
                self.place();
            }
        } else {
            let open = !self.open();
            self.set_open(open, cx);
        }
        cx.notify();
        false
    }

    /// Every quarter second: the clock's text, a full-screen program in front, and the open card closing when the pointer has left it.
    fn housekeeping(&mut self, cx: &mut Context<Self>) {
        let lines = rf_win::dock::clock::system_lines(false);
        if lines.time != self.time || lines.date != self.date {
            self.time = lines.time;
            self.date = lines.date;
            cx.notify();
        }
        let full = rf_win::dock::fullscreen::on_monitor(self.mon.rect);
        if full != self.hidden {
            self.hidden = full;
            island::set_visible(self.hwnd, !full);
            if full {
                self.set_open(false, cx);
            }
        }
        if self.open() && self.press.is_none() {
            let now = backdrop::now_ms();
            let on_card = rf_win::dock::zoomwatch::pointer().is_some_and(|(x, y, _)| {
                let r = self.card_on_screen(now);
                x >= r.left && x < r.right && y >= r.top && y < r.bottom
            });
            match (on_card, self.away_since) {
                (true, _) => self.away_since = None,
                (false, None) => self.away_since = Some(now),
                (false, Some(t)) if now.saturating_sub(t) >= CLOSE_AWAY_MS => self.set_open(false, cx),
                _ => {}
            }
        }
    }

    /// The settings were read again: size, speed, light or dark, monitor.
    fn apply(&mut self, s: &IsletSettings, cx: &mut Context<Self>) {
        self.k = shape::factor(s.scale);
        self.speed = s.speed;
        if let Some(mon) = monitor_for(s.screen) {
            if mon != self.mon {
                self.mon = mon;
                self.dev = mon.scale();
                self.offset = 0;
            }
        }
        self.glass.borrow_mut().sync(!s.light, self.dev, backdrop::now_ms());
        self.place();
        cx.notify();
    }
}

impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = backdrop::now_ms();
        let (p, moving) = self.openness(now);
        let (pal, fallback, tone_moving) = {
            let g = self.glass.borrow();
            (g.palette(now), g.fallback() || g.plain(), !g.tone_settled(now))
        };
        if moving || tone_moving {
            window.request_animation_frame();
        }
        let k = self.k;
        let f = shape::frame(p, k);
        let g = shape::glass_in_window(f, k);
        // The glass follows the island at every frame, from here: it is one message to the glass engine's thread (no window message),
        // and sent in the same frame as the content it sits under, its edge never lags the island. Shape and radius go as one change.
        let d = self.dev;
        let shape_px = [g[0] * d, g[1] * d, g[2] * d, g[3] * d];
        self.glass.borrow_mut().set_frame(shape_px, f.r);
        // The region (what takes the pointer) is a window change Windows redraws for: while the island moves it is the biggest the move
        // makes it, and fitted to the island once it has settled.
        let held = if moving { shape::frame(shape::envelope(self.from, self.to), k) } else { f };
        let hg = shape::glass_in_window(held, k);
        let (ww, wh) = shape::window_size(k);
        let parts = hit::parts([hg[0] * d, hg[1] * d, hg[2] * d, hg[3] * d], held.r * d, &[], (ww * d).round() as i32, (wh * d).round() as i32);
        if self.region.as_ref() != Some(&parts) {
            self.region = Some(parts.clone());
            let hwnd = self.hwnd;
            // (from the message loop, outside this draw: setting a region sends the window messages)
            cx.foreground_executor()
                .spawn(async move {
                    hit::set_region(hwnd, &parts);
                })
                .detach();
        }
        island_view(self, pal, fallback, p, f, g, cx)
    }
}

fn island_view(me: &Island, pal: Palette, fallback: bool, p: f32, f: shape::Frame, g: [f32; 4], cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let text = pal.text().hsla();
    let dim = pal.text_secondary().hsla();
    // the pill's text fades out in the first half of the opening, the card's in in the second
    let pill_a = (1.0 - p * 2.5).clamp(0.0, 1.0);
    let card_a = ((p - 0.45) * 2.2).clamp(0.0, 1.0);
    let mut body = div()
        .absolute()
        .left(px(g[0]))
        .top(px(g[1]))
        .w(px(f.w))
        .h(px(f.h))
        .rounded(px(f.r))
        .overflow_hidden()
        .text_color(text)
        .on_mouse_down(MouseButton::Left, cx.listener(|me, _, _, cx| me.on_press(cx)));
    if fallback {
        body = body.bg(pal.fallback_fill().hsla());
    }
    // The content is laid out at the size it has at rest (the pill's, the card's) and the island only uncovers it: nothing in it
    // reflows or wraps while the island grows, which is what made the opening look stepped.
    let pill = shape::frame(0.0, k);
    let card = shape::frame(1.0, k);
    if pill_a > 0.0 {
        body = body.child(
            div()
                .absolute()
                .left(px((f.w - pill.w) / 2.0))
                .top(px(0.))
                .w(px(pill.w))
                .h(px(pill.h))
                .flex()
                .items_center()
                .justify_center()
                .opacity(pill_a)
                .text_size(px(14. * k))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .child(me.time.clone()),
        );
    }
    if card_a > 0.0 {
        let line = |size: f32| div().w_full().whitespace_nowrap().overflow_hidden().text_ellipsis().text_size(px(size * k));
        body = body.child(
            v_flex()
                .absolute()
                .left(px((f.w - card.w) / 2.0))
                .top(px(0.))
                .w(px(card.w))
                .h(px(card.h))
                .justify_center()
                .px(px(24. * k))
                .gap(px(2. * k))
                .opacity(card_a)
                .child(line(40.).font_weight(gpui::FontWeight::SEMIBOLD).child(me.time.clone()))
                .child(line(14.).text_color(dim).child(me.date.clone()))
                .child(line(12.).mt(px(8. * k)).text_color(dim).child(t!("Music, battery, file sharing and more come in the next versions."))),
        );
    }
    div().size_full().relative().child(body)
}

/// The monitor the island stands on: the primary one, or the one under the pointer.
fn monitor_for(screen: IsletScreen) -> Option<MonitorInfo> {
    if screen == IsletScreen::Pointer {
        if let Some((x, y, _)) = rf_win::dock::zoomwatch::pointer() {
            let on = rf_win::dock::monitors::displays()
                .into_iter()
                .map(|d| d.info)
                .find(|m| x >= m.rect.left && x < m.rect.right && y >= m.rect.top && y < m.rect.bottom);
            if on.is_some() {
                return on;
            }
        }
    }
    rf_win::dock::primary_monitor()
}

/// The island's process (`rustyfiles.exe --islet`), with the settings loaded and the application running: opens the island and keeps it
/// up to date until it is told to stop or its switch goes off.
pub fn run(messages: Option<UnboundedReceiver<String>>, cx: &mut App) {
    let s = cx.global::<Settings>().islet.clone();
    if !s.enabled {
        // started by hand with the switch off: nothing to show
        log::info!("islet: the switch is off; ending");
        cx.quit();
        return;
    }
    // the island's tone is its own setting (Islet: dark unless "light" is on), not the brightness behind it
    backdrop::set_adaptive(false);
    let Some(mon) = monitor_for(s.screen) else {
        log::error!("islet: no monitor to stand on");
        cx.quit();
        return;
    };
    let dev = mon.scale();
    let k = shape::factor(s.scale);
    let lines = rf_win::dock::clock::system_lines(false);
    let glass = Rc::new(RefCell::new(IslandGlass::new()));
    let mut me = Island {
        glass: glass.clone(),
        hwnd: 0,
        mon,
        dev,
        k,
        speed: s.speed,
        offset: 0,
        from: 0.0,
        to: 0.0,
        since: 0,
        press: None,
        away_since: None,
        hidden: false,
        time: lines.time,
        date: lines.date,
        region: None,
    };
    let rect = me.window_rect();
    let (x, y, w, h) = (rect.left as f32 / dev, rect.top as f32 / dev, rect.width() as f32 / dev, rect.height() as f32 / dev);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(x), px(y)), size(px(w), px(h))))),
        titlebar: None,
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let slot: Rc<RefCell<Option<Entity<Island>>>> = Rc::new(RefCell::new(None));
    let put = slot.clone();
    let handle = match cx.open_window(opts, move |window, cx| {
        me.hwnd = crate::look::window::hwnd_of(window);
        let view = cx.new(|_| me);
        *put.borrow_mut() = Some(view.clone());
        view
    }) {
        Ok(h) => h,
        Err(e) => {
            log::error!("islet: cannot open the island: {e:#}");
            cx.quit();
            return;
        }
    };
    let Some(view) = slot.borrow_mut().take() else {
        cx.quit();
        return;
    };
    let _ = handle;
    let (hwnd, first_shape) = {
        let me = view.read(cx);
        let f = shape::frame(0.0, k);
        let g = shape::glass_in_window(f, k);
        (me.hwnd, ([g[0] * dev, g[1] * dev, g[2] * dev, g[3] * dev], f.r))
    };
    // style, place and region first, then the glass (as the Dock's `start_windows`), from the message loop
    {
        let glass = glass.clone();
        let light = s.light;
        cx.foreground_executor()
            .spawn(async move {
                if let Err(e) = island::make_island(hwnd) {
                    log::warn!("islet: island style: {e:#}");
                }
                island::place(hwnd, rect);
                let (shape_px, r) = first_shape;
                let (ww, wh) = (rect.width(), rect.height());
                hit::set_region(hwnd, &hit::parts(shape_px, r * dev, &[], ww, wh));
                let mut g = glass.borrow_mut();
                g.set_frame(shape_px, r);
                g.start(hwnd, !light, dev, backdrop::now_ms());
            })
            .detach();
    }
    log::info!("islet: the island is up ({}x{} device px at {},{})", rect.width(), rect.height(), rect.left, rect.top);

    // the glass: looked at often until it runs, then now and then (a glass lost later is noticed)
    {
        let glass = glass.clone();
        let view = view.downgrade();
        cx.spawn(async move |cx| {
            loop {
                let (changed, settled) = {
                    let mut g = glass.borrow_mut();
                    let now = backdrop::now_ms();
                    (g.tick(now) | g.poll_tone(now), g.settled())
                };
                if changed && view.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(if settled { 1000 } else { 100 })).await;
            }
        })
        .detach();
    }

    // the clock, full-screen programs, the open card closing by itself
    {
        let view = view.downgrade();
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                if view.update(cx, |me, cx| me.housekeeping(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    // messages from the main rustyfiles
    if let Some(mut rx) = messages {
        let glass = glass.clone();
        cx.spawn(async move |cx| {
            while let Some(line) = rx.next().await {
                match control::parse_command(&line) {
                    Command::Stop => {
                        log::info!("islet: told to stop");
                        glass.borrow_mut().release();
                        cx.update(|cx| cx.quit());
                        break;
                    }
                    Command::Reload => {
                        let fresh = cx.background_executor().spawn(async { Settings::load() }).await;
                        let off = cx.update(|cx| {
                            fresh.apply_side_effects();
                            let islet = fresh.islet.clone();
                            cx.set_global(fresh);
                            if !islet.enabled {
                                return true;
                            }
                            view.update(cx, |me, cx| me.apply(&islet, cx));
                            false
                        });
                        if off {
                            log::info!("islet: the switch went off");
                            glass.borrow_mut().release();
                            cx.update(|cx| cx.quit());
                            break;
                        }
                    }
                    Command::Nothing => {}
                }
            }
        })
        .detach();
    }
}
