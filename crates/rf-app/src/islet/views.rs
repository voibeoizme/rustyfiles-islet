//! What the island draws: the pill (the time, or the song), the clock card, the player and the big island with the lyrics. Each view is
//! laid out at the size it has at rest and the island only uncovers it while it grows, so nothing reflows during a move; the view
//! that is leaving fades out while the new one fades in.

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_win::sysstatus::media::{self, Transport};

use super::island::{Island, View};
use super::lyrics;
use super::settings::MusicColors;
use super::shape::{self, Size};
use crate::dock::look::Palette;
use crate::t;

/// The colours a view draws with.
#[derive(Clone, Copy)]
struct Look {
    text: Hsla,
    dim: Hsla,
    hover: Hsla,
    track: Hsla,
    /// The music effect's colour (the accent, or the cover's).
    effect: Hsla,
    panel: Hsla,
}

fn alpha(c: Hsla, a: f32) -> Hsla {
    Hsla { a: c.a * a, ..c }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn island(me: &mut Island, pal: Palette, fallback: bool, f: Size, g: [f32; 4], t: f32, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let accent: Hsla = gpui_kit::rgb(rf_win::accent::color()).into();
    let effect = match me.s.music_colors {
        MusicColors::Cover => me.art.as_ref().map_or(accent, |(_, _, c)| *c),
        MusicColors::Skin => accent,
    };
    let look = Look {
        text: pal.text().hsla(),
        dim: pal.text_secondary().hsla(),
        hover: pal.hover_fill().hsla(),
        track: pal.separator().hsla(),
        effect,
        panel: pal.fallback_fill().hsla(),
    };
    let mut body = div()
        .absolute()
        .left(px(g[0]))
        .top(px(g[1]))
        .w(px(f.w))
        .h(px(f.h))
        .rounded(px(f.r))
        .overflow_hidden()
        .text_color(look.text)
        .on_mouse_down(MouseButton::Left, cx.listener(|me, _, _, cx| me.on_press(cx)))
        // dragging the progress bar: followed while the button is held, the track goes there when it is let go
        .on_mouse_move(cx.listener(|me, ev: &MouseMoveEvent, _, cx| {
            if me.seeking.is_some() {
                if ev.pressed_button == Some(MouseButton::Left) {
                    me.seeking = me.bar_fraction(f32::from(ev.position.x)).or(me.seeking);
                    cx.notify();
                } else {
                    me.seek_end(cx);
                }
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(|me, _, _, cx| me.seek_end(cx)))
        .on_mouse_up_out(MouseButton::Left, cx.listener(|me, _, _, cx| me.seek_end(cx)));
    if fallback {
        body = body.bg(look.panel);
    }
    let changing = t < 1.0 && me.prev_view != me.view;
    // the leaving view fades out in the first third of the move, the new one in from a third on
    if changing {
        let a = (1.0 - t * 3.0).clamp(0.0, 1.0);
        if a > 0.0 {
            let prev = me.prev_view;
            body = body.child(content(me, prev, f, g, a, false, look, now, window, cx));
        }
    }
    let a = if changing { ((t - 0.3) * 2.0).clamp(0.0, 1.0) } else { 1.0 };
    if a > 0.0 {
        let view = me.view;
        body = body.child(content(me, view, f, g, a, true, look, now, window, cx));
    }
    div().size_full().relative().child(body)
}

/// One view's content, at its own size, centred in the island as it is now.
#[allow(clippy::too_many_arguments)]
fn content(me: &mut Island, view: View, f: Size, g: [f32; 4], a: f32, current: bool, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let size = me.size_of(view);
    let left = (f.w - size.w) / 2.0;
    let k = me.k;
    let inner = match view {
        View::Rest if me.has_music() => music_pill(me, size, look, now, window),
        View::Rest => time_pill(me, size),
        View::Clock => clock_card(me, size, look),
        View::Player => {
            let pad = 18. * k;
            if current {
                me.bar = Some((g[0] + left + pad, size.w - 2. * pad));
            }
            player(me, size, pad, look, now, window, cx)
        }
        View::Big => {
            let pad = 20. * k;
            if current {
                me.bar = Some((g[0] + left + pad, size.w - 2. * pad));
            }
            big(me, size, pad, look, now, window, cx)
        }
    };
    div().absolute().left(px(left)).top(px(0.)).w(px(size.w)).h(px(size.h)).opacity(a).child(inner)
}

fn time_pill(me: &Island, size: Size) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size.h * 0.39))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(me.time.clone())
}

fn clock_card(me: &Island, size: Size, look: Look) -> Div {
    let k = me.k;
    let line = |s: f32| div().w_full().whitespace_nowrap().overflow_hidden().text_ellipsis().text_size(px(s * k));
    v_flex()
        .w(px(size.w))
        .h(px(size.h))
        .justify_center()
        .px(px(24. * k))
        .gap(px(2. * k))
        .child(line(40.).font_weight(gpui::FontWeight::SEMIBOLD).child(me.time.clone()))
        .child(line(14.).text_color(look.dim).child(me.date.clone()))
        .child(line(12.).mt(px(8. * k)).text_color(look.dim).child(t!("Battery, file sharing and more come in the next versions.")))
}

fn music_pill(me: &Island, size: Size, look: Look, now: u64, window: &mut Window) -> Div {
    let k = me.k;
    let (title, playing) = me.snap.session.as_ref().map_or((String::new(), false), |m| (m.title.clone(), m.playing));
    let art = 24. * k;
    let pad = 7. * k;
    let bars_w = 4. * 3. * k + 3. * 2. * k;
    let text_w = (size.w - 2. * pad - art - bars_w - 20. * k - 6. * k).max(10.);
    h_flex()
        .size_full()
        .px(px(pad))
        .gap(px(10. * k))
        .items_center()
        .child(art_box(me, art, 7. * k, look, now, false))
        .child(marquee(window, &title, text_w, 13. * k, true, look.text, now.saturating_sub(me.track_since)))
        .child(bars(k, look.effect, playing, now).ml(px(6. * k)))
}

#[allow(clippy::too_many_arguments)]
fn player(me: &Island, size: Size, pad: f32, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let Some(m) = me.snap.session.clone() else { return div() };
    let iw = size.w - 2. * pad;
    let art = 64. * k;
    let text_w = iw - art - 14. * k;
    let since = now.saturating_sub(me.track_since);
    let head = h_flex()
        .w(px(iw))
        .h(px(art))
        .gap(px(14. * k))
        .items_center()
        .child(art_box(me, art, 14. * k, look, now, true))
        .child(
            v_flex()
                .w(px(text_w))
                .gap(px(2. * k))
                .child(marquee(window, &m.title, text_w, 16. * k, true, look.text, since))
                .child(marquee(window, &m.artist, text_w, 13. * k, false, look.dim, since))
                .child(div().text_size(px(11. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(m.app.clone())),
        );
    let b = 34. * k;
    let controls = h_flex()
        .w(px(iw))
        .h(px(40. * k))
        .relative()
        .justify_center()
        .items_center()
        .gap(px(8. * k))
        .child(button("islet-back10", L::RotateCcw, b, me.position().is_some(), look, cx, |me, _| me.jump(-10_000)))
        .child(button("islet-prev", L::SkipBack, b, m.can_previous, look, cx, |me, _| me.transport(Transport::Previous)))
        .child(button("islet-play", if m.playing { L::Pause } else { L::Play }, 40. * k, m.can_toggle, look, cx, |me, _| me.transport(Transport::PlayPause)))
        .child(button("islet-next", L::SkipForward, b, m.can_next, look, cx, |me, _| me.transport(Transport::Next)))
        .child(button("islet-fwd10", L::RotateCw, b, me.position().is_some(), look, cx, |me, _| me.jump(10_000)))
        .child(div().absolute().right_0().child(button("islet-output", output_icon(&me.audio.device), 30. * k, me.audio.devices.len() > 1, look, cx, |me, cx| me.toggle_devices(cx))));
    let mut col = v_flex()
        .size_full()
        .relative()
        .px(px(pad))
        .pt(px(pad))
        .child(head)
        .child(div().h(px(10. * k)))
        .child(progress(me, iw, look, cx))
        .child(div().h(px(4. * k)))
        .child(controls);
    if me.devices_open {
        col = col.child(devices(me, pad, look, cx));
    }
    col
}

#[allow(clippy::too_many_arguments)]
fn big(me: &Island, size: Size, pad: f32, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let Some(m) = me.snap.session.clone() else { return div() };
    let iw = size.w - 2. * pad;
    let art = 48. * k;
    let b = 30. * k;
    let since = now.saturating_sub(me.track_since);
    let text_w = iw - art - 12. * k - 3. * b - 8. * k;
    let head = h_flex()
        .w(px(iw))
        .h(px(art))
        .gap(px(12. * k))
        .items_center()
        .child(art_box(me, art, 11. * k, look, now, true))
        .child(
            v_flex()
                .w(px(text_w))
                .child(marquee(window, &m.title, text_w, 15. * k, true, look.text, since))
                .child(marquee(window, &m.artist, text_w, 12. * k, false, look.dim, since)),
        )
        .child(
            h_flex()
                .gap(px(4. * k))
                .child(button("islet-big-prev", L::SkipBack, b, m.can_previous, look, cx, |me, _| me.transport(Transport::Previous)))
                .child(button("islet-big-play", if m.playing { L::Pause } else { L::Play }, b, m.can_toggle, look, cx, |me, _| me.transport(Transport::PlayPause)))
                .child(button("islet-big-next", L::SkipForward, b, m.can_next, look, cx, |me, _| me.transport(Transport::Next))),
        );
    let lyric_h = size.h - 2. * pad - art - 12. * k - 34. * k;
    v_flex()
        .size_full()
        .px(px(pad))
        .pt(px(pad))
        .child(head)
        .child(lyrics_view(me, iw, lyric_h, look))
        .child(progress(me, iw, look, cx))
}

/// The lyrics around the line being sung: the one before, the line itself (bigger, may take two lines), two after.
fn lyrics_view(me: &Island, w: f32, h: f32, look: Look) -> Div {
    let k = me.k;
    let boxed = || v_flex().w(px(w)).h(px(h)).justify_center().gap(px(6. * k)).overflow_hidden();
    let note = |s: &str| boxed().items_center().child(div().text_size(px(13. * k)).text_color(look.dim).child(s.to_string()));
    if !me.s.lyrics {
        return note(t!("Lyrics are off (Settings › Islet › Music)."));
    }
    if me.lyrics.is_empty() {
        return note(if me.lyrics_loading { t!("Looking for lyrics…") } else { t!("No synced lyrics for this song.") });
    }
    let pos = me.position().map_or(0, |(p, _)| p);
    let cur = lyrics::current(&me.lyrics, pos);
    let line = |i: Option<usize>| i.and_then(|i| me.lyrics.get(i)).map_or(String::new(), |l| l.text.clone());
    let small = |s: String, a: f32| div().w(px(w)).text_size(px(14. * k)).text_color(alpha(look.dim, a)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(s);
    let next = |n: usize| Some(cur.map_or(n - 1, |c| c + n));
    let now_line = cur.map(|c| line(Some(c))).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "♪".to_string());
    boxed()
        .child(small(cur.and_then(|c| c.checked_sub(1)).map_or(String::new(), |p| line(Some(p))), 0.6))
        .child(div().w(px(w)).text_size(px(19. * k)).font_weight(gpui::FontWeight::SEMIBOLD).line_clamp(2).child(now_line))
        .child(small(line(next(1)), 1.0))
        .child(small(line(next(2)), 0.6))
}

/// The progress bar (drag or click to go there) and the times under it.
fn progress(me: &Island, w: f32, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let (pos, len) = me.position().unwrap_or((0, 0));
    let frac = me.seeking.unwrap_or(if len > 0 { pos as f32 / len as f32 } else { 0.0 }).clamp(0.0, 1.0);
    let shown = if me.seeking.is_some() { (frac * len as f32) as u64 } else { pos };
    let thick = if me.seeking.is_some() { 6. } else { 4. } * k;
    let knob = 10. * k;
    let bar = div()
        .id("islet-bar")
        .w(px(w))
        .h(px(14. * k))
        .relative()
        .when(len > 0, |d| {
            d.cursor_pointer().on_mouse_down(
                MouseButton::Left,
                cx.listener(|me, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(f) = me.bar_fraction(f32::from(ev.position.x)) {
                        me.seeking = Some(f);
                        cx.notify();
                    }
                }),
            )
        })
        .child(div().absolute().left_0().top(px((14. * k - thick) / 2.)).w(px(w)).h(px(thick)).rounded_full().bg(look.track))
        .child(div().absolute().left_0().top(px((14. * k - thick) / 2.)).w(px(w * frac)).h(px(thick)).rounded_full().bg(look.text))
        .when(len > 0, |d| d.child(div().absolute().left(px(w * frac - knob / 2.)).top(px((14. * k - knob) / 2.)).size(px(knob)).rounded_full().bg(look.text)));
    let times = h_flex()
        .w(px(w))
        .justify_between()
        .text_size(px(11. * k))
        .text_color(look.dim)
        .child(if len > 0 { media::clock(shown) } else { String::new() })
        .child(if len > 0 { format!("-{}", media::clock(len.saturating_sub(shown))) } else { String::new() });
    v_flex().w(px(w)).child(bar).child(times)
}

/// The output devices, over the player's lower half; a click on one makes it Windows' default output.
fn devices(me: &Island, pad: f32, look: Look, cx: &mut Context<Island>) -> impl IntoElement {
    let k = me.k;
    let mut list = v_flex()
        .absolute()
        .right(px(pad))
        .bottom(px(46. * k))
        .w(px(240. * k))
        .p(px(4. * k))
        .rounded(px(12. * k))
        .bg(Hsla { a: 0.96, ..look.panel })
        .child(div().px(px(8. * k)).py(px(4. * k)).text_size(px(11. * k)).text_color(look.dim).child(t!("Play on")));
    for (i, d) in me.audio.devices.iter().take(6).enumerate() {
        let id = d.id.clone();
        list = list.child(
            h_flex()
                .id(("islet-device", i))
                .px(px(8. * k))
                .py(px(6. * k))
                .gap(px(8. * k))
                .rounded(px(8. * k))
                .cursor_pointer()
                .hover(|s| s.bg(look.hover))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, _, cx| {
                        cx.stop_propagation();
                        me.choose_output(id.clone(), cx);
                    }),
                )
                .child(Icon::new(output_icon(&d.name)).size(px(14. * k)).text_color(if d.default { look.effect } else { look.dim }))
                .child(div().flex_1().text_size(px(12. * k)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(d.name.clone()))
                .when(d.default, |r| r.child(Icon::new(L::Check).size(px(14. * k)).text_color(look.effect))),
        );
    }
    list
}

fn output_icon(name: &str) -> L {
    let n = name.to_lowercase();
    if ["head", "tai nghe", "airpods", "buds", "earphone", "hands-free"].iter().any(|w| n.contains(w)) { L::Headphones } else { L::Volume2 }
}

/// A round button. A press on it is its own: the island under it does not take it as a click or a drag.
fn button(id: &'static str, icon: L, size: f32, enabled: bool, look: Look, cx: &mut Context<Island>, on: impl Fn(&mut Island, &mut Context<Island>) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(size))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).size(px(size * 0.5)).text_color(if enabled { look.text } else { alpha(look.text, 0.35) }))
        .when(enabled, |d| {
            d.cursor_pointer().hover(|s| s.bg(look.hover)).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, _, _, cx| {
                    cx.stop_propagation();
                    on(me, cx);
                    cx.notify();
                }),
            )
        })
}

/// The cover (or a note when there is none), with the music effect's glow around it on the cards (`glow`).
fn art_box(me: &Island, size: f32, radius: f32, look: Look, now: u64, glow: bool) -> Div {
    let pic = match &me.art {
        Some((_, img, _)) => gpui_kit::img(img.clone()).size(px(size)).rounded(px(radius)).into_any_element(),
        None => div()
            .size(px(size))
            .rounded(px(radius))
            .bg(look.hover)
            .flex()
            .items_center()
            .justify_center()
            .child(Icon::new(L::Music).size(px(size * 0.45)).text_color(look.dim))
            .into_any_element(),
    };
    let effect = me.s.effect();
    if !glow || effect == "none" || effect == "eq" {
        return div().flex_shrink_0().child(pic);
    }
    let playing = me.playing();
    let wave = |period: f32| ((now as f32 / period).sin() + 1.0) / 2.0;
    // neon: a steady ring; breathe: a slow swell; pulse: a quick beat; the other effects use the neon ring until they are made
    let strength = match effect {
        "breathe" if playing => 0.25 + 0.5 * wave(900.0),
        "pulse" if playing => 0.25 + 0.6 * wave(260.0),
        _ => 0.8,
    };
    let ring = 2.0 * me.k;
    div()
        .flex_shrink_0()
        .p(px(ring + me.k))
        .rounded(px(radius + ring + me.k))
        .border(px(ring))
        .border_color(alpha(look.effect, strength))
        .bg(alpha(look.effect, 0.18 * strength))
        .child(pic)
}

/// The "now playing" bars: they move while the music plays and rest low while it is paused.
fn bars(k: f32, color: Hsla, playing: bool, now: u64) -> Div {
    const SPEED: [f32; 4] = [5.1, 7.3, 4.2, 6.4];
    const PHASE: [f32; 4] = [0.0, 1.3, 2.1, 0.7];
    let h = 14. * k;
    let mut row = h_flex().h(px(h)).items_end().gap(px(2. * k)).flex_shrink_0();
    for i in 0..4 {
        let level = if playing { 0.3 + 0.7 * ((now as f32 / 1000.0 * SPEED[i] + PHASE[i]).sin().abs()) } else { 0.25 };
        row = row.child(div().w(px(3. * k)).h(px(h * level)).rounded(px(1.5 * k)).bg(color));
    }
    row
}

/// How wide a text is drawn (logical px).
fn text_width(window: &Window, text: &str, size: f32, bold: bool) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut font = window.text_style().font();
    if bold {
        font.weight = gpui::FontWeight::SEMIBOLD;
    }
    let run = TextRun { len: text.len(), font, color: Hsla::default(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().layout_line(text, px(size), &[run], None).width)
}

/// A text in a box `w` wide: as it is when it fits, else running round continuously (Islet's rule for titles that do not fit). `ms`:
/// how long the text has been shown (it starts still for a moment).
fn marquee(window: &Window, text: &str, w: f32, size: f32, bold: bool, color: Hsla, ms: u64) -> AnyElement {
    let style = |d: Div| {
        let d = d.text_size(px(size)).text_color(color).whitespace_nowrap();
        if bold { d.font_weight(gpui::FontWeight::SEMIBOLD) } else { d }
    };
    let tw = text_width(window, text, size, bold);
    if tw <= w {
        return style(div().w(px(w)).overflow_hidden()).child(text.to_string()).into_any_element();
    }
    let gap = size * 2.5;
    let off = shape::marquee_offset(tw, gap, 30.0 * size / 14.0, ms);
    style(div().w(px(w)).h(px(size * 1.4)).overflow_hidden().relative())
        .child(
            h_flex()
                .absolute()
                .top_0()
                .left(px(-off))
                .child(div().w(px(tw + gap)).child(text.to_string()))
                .child(div().child(text.to_string())),
        )
        .into_any_element()
}
