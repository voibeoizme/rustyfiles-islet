//! The bubbles beside the island (`acts.rs`): each is a small window of its own, made like the island (a GPUI pop-up with a
//! transparent background, `make_island`) with the Dock's glass behind it (`IslandGlass`, the same HyperGlass engine, a round shape).
//! The island places them, shows and hides them (`Island::sync_bubbles`); a bubble only draws what the island says it holds, and a
//! click on it swaps it with the pill.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::*;
use rf_win::dock::island;
use rf_win::dock::layout::Rect;

use super::island::Island;
use crate::dock::backdrop::{self, IslandGlass};

pub(super) struct Bubble {
    island: WeakEntity<Island>,
    slot: usize,
    glass: Rc<RefCell<IslandGlass>>,
}

impl Render for Bubble {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = backdrop::now_ms();
        let (pal, fallback) = {
            let g = self.glass.borrow();
            (g.palette(now), g.fallback() || g.plain())
        };
        let Some(island) = self.island.upgrade() else { return div() };
        let me = island.read(cx);
        let Some((act, size)) = me.bubble_at(self.slot, now) else { return div() };
        super::views::bubble(me, act, size, pal, fallback, now, self.island.clone())
    }
}

/// A bubble's window and glass, kept by the island.
pub(super) struct BubbleWin {
    pub view: Entity<Bubble>,
    pub hwnd: isize,
    pub glass: Rc<RefCell<IslandGlass>>,
    /// Where it was last put (device px) and whether it shows.
    pub placed: Option<(Rect, bool)>,
}

/// Opens bubble `slot`'s window, hidden until the island places it.
pub(super) fn open(owner: WeakEntity<Island>, slot: usize, dev: f32, light: bool, cx: &mut App) -> Option<BubbleWin> {
    let glass = Rc::new(RefCell::new(IslandGlass::new()));
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(40.), px(40.))))),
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
    let made: Rc<RefCell<Option<(Entity<Bubble>, isize)>>> = Rc::new(RefCell::new(None));
    let put = made.clone();
    let mine = glass.clone();
    if let Err(e) = cx.open_window(opts, move |window, cx| {
        let hwnd = crate::look::window::hwnd_of(window);
        let view = cx.new(|_| Bubble { island: owner, slot, glass: mine });
        *put.borrow_mut() = Some((view.clone(), hwnd));
        view
    }) {
        log::warn!("islet: cannot open bubble {slot}: {e:#}");
        return None;
    }
    let (view, hwnd) = made.borrow_mut().take()?;
    {
        let glass = glass.clone();
        cx.foreground_executor()
            .spawn(async move {
                if let Err(e) = island::make_island(hwnd) {
                    log::warn!("islet: bubble style: {e:#}");
                }
                glass.borrow_mut().start(hwnd, !light, dev, backdrop::now_ms());
            })
            .detach();
    }
    // its glass, looked at like the island's
    {
        let glass = glass.clone();
        let weak = view.downgrade();
        cx.spawn(async move |cx| {
            loop {
                let (changed, settled) = {
                    let mut g = glass.borrow_mut();
                    let now = backdrop::now_ms();
                    (g.tick(now) | g.poll_tone(now), g.settled())
                };
                if changed && weak.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(if settled { 1000 } else { 100 })).await;
            }
        })
        .detach();
    }
    Some(BubbleWin { view, hwnd, glass, placed: None })
}
