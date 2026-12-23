//! What the island draws: the pill (the time, or the song), the clock card, the player and the big island with the lyrics. Each view is
//! laid out at the size it has at rest and the island only uncovers it while it grows, so nothing reflows during a move; the view
//! that is leaving fades out while the new one fades in.

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_win::sysstatus::media::{self, Transport};

use super::acts::Act;
use super::clock::{self, ClockMode};
use super::clips::{self, Content};
use super::island::{Island, Notice, Side, Tab, View, WHEEL_ALARM, WHEEL_TIMER};
use super::lyrics;
use super::settings::{IdleLayout, MusicColors};
use super::shape::{self, Size};
use super::share::{self, InState};
use crate::glass::Palette;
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
fn look_of(me: &Island, pal: Palette) -> Look {
    let accent: Hsla = gpui_kit::rgb(rf_win::accent::color()).into();
    let effect = match me.s.music_colors {
        MusicColors::Cover => me.art.as_ref().map_or(accent, |(_, _, c)| *c),
        MusicColors::Skin => accent,
    };
    Look {
        text: pal.text().hsla(),
        dim: pal.text_secondary().hsla(),
        hover: pal.hover_fill().hsla(),
        track: pal.separator().hsla(),
        effect,
        panel: pal.fallback_fill().hsla(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn island(me: &mut Island, pal: Palette, fallback: bool, neutral: bool, f: Size, g: [f32; 4], t: f32, now: u64, window: &mut Window, cx: &mut Context<Island>) -> (Div, Vec<[f32; 4]>) {
    let mut look = look_of(me, pal);
    if neutral {
        look.panel.a = 1.;
    }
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
        // a right click opens the clock card whatever plays (the timer, the stopwatch, the batteries)
        .on_mouse_down(MouseButton::Right, cx.listener(|me, _, _, cx| me.open_clock(cx)))
        // the wheel over the resting island: the volume, with Ctrl the brightness
        .on_scroll(cx.listener(|me, e: &ScrollEvent, _, cx| me.wheel_island(e, cx)))
        // dragging the progress bar: followed while the button is held, the track goes there when it is let go
        .on_mouse_move(cx.listener(|me, ev: &MouseMoveEvent, _, cx| {
            // Moving between split pills can stay inside the same window.
            me.check_hover(cx);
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
        .on_mouse_up_out(MouseButton::Left, cx.listener(|me, _, _, cx| me.seek_end(cx)))
        // files dragged onto the island: sent to a device on the network
        .on_drag_move::<ExternalPaths>(cx.listener(|me, _: &DragMoveEvent<ExternalPaths>, _, cx| me.drag_over(cx)))
        .on_drop(cx.listener(|me, paths: &ExternalPaths, _, cx| me.dropped(paths.paths().to_vec(), cx)))
        .id("islet-body")
        .on_hover(cx.listener(|me, _: &bool, _, cx| me.check_hover(cx)));
    // Use the split layout from the first frame back to rest, including during a resize.
    if me.view == View::Rest && me.s.idle_layout != IdleLayout::Single
        && me.main_act().is_none() && me.flash_now(now).is_none()
        && (me.copied_at == 0 || now.saturating_sub(me.copied_at) >= 1500)
        && let Some((row, frames)) = split_idle(me, f, g, look, fallback, now, window)
    {
        return (div().size_full().relative().child(body.child(row)), frames);
    }
    if fallback {
        body = body.bg(look.panel);
    }
    let hub_view = |v: View| matches!(v, View::Clock | View::Big);
    let changing = t < 1.0 && me.prev_view != me.view;
    // another tab of the same card: the row of tabs stays, the bodies cross-fade as a view's do
    let tab_changing = !changing && t < 1.0 && hub_view(me.view) && me.prev_tab != me.tab;
    // growing, the leaving view fades out in the first third of the move and the new one in once the island is nearly grown;
    // shrinking, the mirror: the leaving view goes while the shape still waits, the new one comes once it has nearly shrunk
    let (out_a, in_a) = shape::fades(!shape::grows(me.from, me.to), t);
    let in_a = if changing || tab_changing { in_a } else { 1.0 };
    if (changing || tab_changing) && out_a > 0.0 {
        let (prev, tab) = (me.prev_view, me.prev_tab);
        body = body.child(content(me, prev, tab, f, g, out_a, false, look, now, window, cx));
    }
    if in_a > 0.0 {
        let (view, tab) = (me.view, me.tab);
        body = body.child(content(me, view, tab, f, g, in_a, true, look, now, window, cx));
    }
    // the row of tabs and buttons: one, as wide as the island is now (the tabs keep to the left edge, the buttons to the right one,
    // so they spread and gather with the island), the same size on every tab; it fades only when the island becomes something else
    let head_a = match (hub_view(me.prev_view), hub_view(me.view)) {
        _ if !changing => hub_view(me.view).then_some(1.0),
        (true, true) => Some(1.0),
        (false, true) => Some(in_a),
        (true, false) => Some(out_a),
        (false, false) => None,
    };
    if let Some(a) = head_a.filter(|a| *a > 0.0) {
        body = body.child(div().absolute().left(px(0.)).top(px(0.)).w(px(f.w)).h(px(shape::HEAD_H * me.k)).opacity(a).child(header(me, f.w, look, cx)));
    }
    (div().size_full().relative().child(body), Vec::new())
}

/// One view's content, at its own size, centred in the island as it is now.
#[allow(clippy::too_many_arguments)]
fn content(me: &mut Island, view: View, tab: Tab, f: Size, g: [f32; 4], a: f32, current: bool, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let size = me.size_with(view, tab);
    let left = (f.w - size.w) / 2.0;
    let k = me.k;
    let inner = match view {
        View::Rest if me.copied_at != 0 && now.saturating_sub(me.copied_at) < 1500 => copied_pill(me, look),
        View::Rest if me.flash_now(now).is_some() => flash_pill(me, size, look, now, window),
        View::Rest if me.main_act() == Some(Act::Music) => music_pill(me, size, look, now, window),
        View::Rest if me.main_act() == Some(Act::Download) => download_pill(me, size, look, now, window),
        View::Rest if me.main_act() == Some(Act::Record) => rec_pill(me, look, now),
        View::Rest => {
            let parts = idle_parts(me);
            let (width, scale, text_w) = time_pill_width(me, &parts, window, now);
            // During a transition the single pill is only a temporary surface.
            if (me.s.idle_layout == IdleLayout::Single || !me.current(now).2) && (width / k - me.rest_w).abs() > 0.5 {
                me.rest_w = width / k;
                window.request_animation_frame();
            }
            time_pill(me, size, look, now, window, parts, scale, text_w)
        }
        View::Clock | View::Big => {
            if current && tab == Tab::Home {
                // (the music card's bar: the island's padding, then the card's)
                me.bar = Some((g[0] + left + (shape::HOME_PAD + CARD_PAD) * k, (MUSIC_W - 2. * CARD_PAD) * k));
            }
            hub(me, tab, size, look, now, window, cx)
        }
        View::Paste => paste_card(me, size, look, cx),
        View::Notice => notice(me, size, look, now, cx),
        View::Share => share_card(me, size, look, cx),
        View::Offer => offer_card(me, size, look, cx),
        View::Phone => phone_card(me, size, look, cx),
        View::Downloads => downloads_card(me, size, look, now, window, cx),
        View::RecordSetup => record_setup(me, size, look, cx),
        View::Recording => recording_card(me, size, look, now, cx),
        View::ClockMini => clock_mini(me, size, look, now, window, cx),
        View::Player => {
            let pad = 18. * k;
            if current {
                me.bar = Some((g[0] + left + pad, size.w - 2. * pad));
            }
            player(me, size, pad, look, now, window, cx)
        }
    };
    div().absolute().left(px(left)).top(px(0.)).w(px(size.w)).h(px(size.h)).opacity(a).child(inner)
}

use crate::rest::{self, RestItem};

fn idle_parts(me: &Island) -> Vec<(RestItem, String)> {
    use chrono::Datelike;
    use RestItem::*;
    me.idle_items().into_iter().filter_map(|item| {
        let text = match item {
            Weather => me.weather?.text(),
            Time => me.time.clone(),
            Date => me.date.clone(),
            Lunar => {
                let day = chrono::Utc::now() + chrono::Duration::hours(7);
                rest::lunar_label(day.year(), day.month(), day.day())
            }
            Battery => {
                let b = rest::battery_part(&me.battery, &me.bt_batteries)?;
                format!("{}{}%", b.label.map(|n| format!("{n} ")).unwrap_or_default(), b.percent)
            }
            Countdown => {
                let name = me.s.countdown_name.trim();
                let name = if name.is_empty() { item.title() } else { name };
                match me.idle_count()? {
                    rest::Count::Today => t!("{name} is today").replace("{name}", name),
                    rest::Count::Left(days) => t!("{name}: {days} days left").replace("{days}", &days.to_string()).replace("{name}", name),
                }
            }
            Text => rest::clip_text(&me.s.rest_text),
        };
        Some((item, text))
    }).collect()
}

// Keep the percentage fixed even when a Bluetooth device has a long name.
fn battery_label(text: &str) -> (&str, &str) {
    text.rsplit_once(' ').unwrap_or(("", text))
}

fn battery_width(window: &Window, text: &str, k: f32) -> f32 {
    let (name, percent) = battery_label(text);
    let extra = if name.is_empty() { 0. } else { text_width(window, name, 11. * k, true).min(60. * k) + 3. * k };
    text_width(window, percent, 11. * k, true).ceil() + 11. * k + extra
}

fn idle_battery(me: &Island, text: &str, k: f32) -> Div {
    let Some(b) = rest::battery_part(&me.battery, &me.bt_batteries) else { return div() };
    let fill = if b.charging { rgb(0x43d3a2) } else if b.percent <= 20 { rgb(0xff8179) } else { rgb(0xf5f5f5) };
    let (name, percent) = battery_label(text);
    let body = h_flex().h(px(16. * k)).px(px(4. * k)).items_center().rounded(px(4. * k)).bg(fill)
        .text_size(px(11. * k)).line_height(px(16. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0x141414))
        .when(!name.is_empty(), |d| d.gap(px(3. * k)).child(div().max_w(px(60. * k)).overflow_hidden().text_ellipsis().child(name.to_owned())))
        .child(div().flex_shrink_0().child(percent.to_owned()));
    h_flex().items_center().gap(px(k)).child(body).child(div().w(px(2. * k)).h(px(6. * k)).rounded_full().bg(fill))
}

/// The same frames clip the native glass and define the gaps that pass clicks through.
fn split_idle(me: &mut Island, f: Size, g: [f32; 4], look: Look, fallback: bool, now: u64, window: &Window) -> Option<(Div, Vec<[f32; 4]>)> {
    use RestItem::*;
    let parts = idle_parts(me);
    let groups = rest::groups(me.s.idle_layout, &parts);
    if groups.len() < 2 {
        return None;
    }
    let k = me.k;
    let fs = shape::PILL.h * k * 0.39;
    let gap = 9. * k;
    let widths: Vec<f32> = parts.iter().map(|(item, text)| match item {
        Weather => fs * 1.1 + 4. * k + text_width(window, text, fs, false),
        Battery => battery_width(window, text, k),
        Countdown | Text => text_width(window, text, fs, false).min(132. * k),
        _ => text_width(window, text, fs, *item == Time),
    }).collect();
    let natural: Vec<f32> = groups.iter().map(|group| {
        28. * k + 18. * k * (group.len() - 1) as f32 + group.iter().map(|&i| widths[i]).sum::<f32>()
    }).collect();
    let total = natural.iter().sum::<f32>();
    let gaps = gap * (groups.len() - 1) as f32;
    let target = (total + gaps).min(rest::MAX_W * k);
    if (target / k - me.rest_w).abs() > 0.5 {
        me.rest_w = target / k;
        window.request_animation_frame();
    }
    let (base, t, moving) = me.current(now);
    let collapsing = moving && me.prev_view != View::Rest;
    let scale = ((base.w - gaps) / total).clamp(0.1, 1.);
    let unit = k * scale;
    let fs = fs * scale;
    let mut row = div().relative().size_full();
    // Draw the final columns throughout the collapse. Only the glass joins them while
    // the card is tall, then its inner edges pull apart before the motion finishes.
    let mut bounds = shape::in_window(base, k);
    let tall = collapsing && base.h > shape::PILL.h * k * 1.65;
    if collapsing {
        bounds[2] = bounds[2].min(target);
        bounds[0] = g[0] + (f.w - bounds[2]) * 0.5;
        if tall { bounds[3] = shape::PILL.h * k; }
    }
    let columns = rest::pill_frames(bounds, &natural, gap);
    let progress = if collapsing { (t - 0.32) / 0.42 } else { 1. };
    let frames = if tall { Vec::new() } else { rest::split_frames(&columns, gap, progress, &me.pill_hover, k) };
    if fallback {
        if tall {
            row = row.bg(look.panel);
        } else {
            for &[x, _, w, h] in &frames {
                row = row.child(div().absolute().left(px(x - g[0])).top_0().w(px(w)).h(px(h)).rounded(px(h / 2.)).bg(look.panel));
            }
        }
    }
    let opacity = if collapsing { shape::fades(true, t).1 } else { 1. };
    for (index, (group, &[left, _, w, h])) in groups.iter().zip(&columns).enumerate() {
        let x = left - g[0];
        // Keep the row at its final baseline when the tall card starts clipping into pills.
        let height = if collapsing { shape::PILL.h * k } else { frames.get(index).map_or(h, |frame| frame[3]) };
        let mut pill = h_flex().absolute().left(px(x)).top_0().w(px(w)).h(px(height))
            .opacity(opacity).overflow_hidden()
            .items_center().justify_center().text_size(px(fs)).whitespace_nowrap();
        for (pos, &i) in group.iter().enumerate() {
            let (item, text) = &parts[i];
            if pos > 0 {
                let prev = parts[group[pos - 1]].0;
                let mut separator = h_flex().w(px(18. * unit)).justify_center().items_center();
                if prev == Weather || *item == Weather {
                    separator = separator.child(div().w(px(1.)).h(px(fs)).bg(alpha(look.text, 0.22)));
                } else if matches!((prev, *item), (Time, Date) | (Date, Time)) {
                    separator = separator.child(div().size(px(3. * unit)).rounded_full().bg(look.dim));
                }
                pill = pill.child(separator);
            }
            pill = match item {
                Weather => {
                    let weather = me.weather?;
                    pill.child(h_flex().items_center().gap(px(4. * unit))
                        .child(Icon::new(weather_icon(weather.code, weather.is_day)).size(px(fs * 1.1))).child(text.clone()))
                }
                Time => pill.child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(text.clone())),
                Battery => pill.child(idle_battery(me, text, unit)),
                Text | Countdown => pill.child(marquee(window, text, widths[i] * scale, fs, false, look.dim, now)),
                _ => pill.child(div().text_color(look.dim).child(text.clone())),
            };
        }
        row = row.child(pill);
    }
    Some((row, frames))
}

fn time_pill(me: &Island, size: Size, look: Look, now: u64, window: &Window, parts: Vec<(RestItem, String)>, scale: f32, text_w: f32) -> Div {
    let k = me.k * scale;
    let fs = size.h * 0.39 * scale;
    let mut row = h_flex().size_full().items_center().justify_center().gap(px(12. * k)).text_size(px(fs)).whitespace_nowrap();
    for (item, text) in parts {
        row = match item {
            RestItem::Weather => {
                let Some(w) = me.weather else { continue };
                row.child(h_flex().gap(px(4. * k)).items_center().text_color(look.dim).child(Icon::new(weather_icon(w.code, w.is_day)).size(px(fs * 1.1))).child(text))
            }
            RestItem::Battery => row.child(idle_battery(me, &text, k)),
            RestItem::Time => row.child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(text)),
            RestItem::Text => row.child(marquee(window, &text, text_w, fs, false, look.dim, now)),
            _ => row.child(div().text_color(look.dim).child(text)),
        };
    }
    // (what else runs is in the bubbles beside the pill)
    let main = me.main_act();
    if main == Some(Act::Timer) {
        row = row.child(h_flex().gap(px(4. * k)).items_center().text_color(look.effect).child(Icon::new(L::Timer).size(px(fs * 1.1))).child(clock::countdown_text(me.timer.left(now))));
    } else if main == Some(Act::Stopwatch) {
        row = row.child(h_flex().gap(px(4. * k)).items_center().text_color(look.effect).child(Icon::new(L::Watch).size(px(fs * 1.1))).child(clock::stopwatch_text(me.stopwatch.shown(now))));
    }
    row
}

/// How wide the pill must be for what [`time_pill`] shows (logical px, with `k`): the time, the weather, the timer or stopwatch, and a
/// margin each side. A count is measured with all its digits as 0, so the pill does not move every second.
fn time_pill_width(me: &Island, parts: &[(RestItem, String)], window: &Window, now: u64) -> (f32, f32, f32) {
    let k = me.k;
    let fs = shape::PILL.h * k * 0.39;
    let zeros = |s: String| s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>();
    let part = |text: &str| 12. * k + fs * 1.1 + 4. * k + text_width(window, text, fs, false);
    let mut w = (32. + 12. * parts.len().saturating_sub(1) as f32) * k;
    let mut own = 0.;
    for (item, text) in parts {
        match item {
            RestItem::Weather => w += part(text) - 12. * k,
            RestItem::Battery => w += battery_width(window, text, k),
            RestItem::Text => own = text_width(window, text, fs, false),
            _ => w += text_width(window, text, fs, *item == RestItem::Time),
        }
    }
    match me.main_act() {
        Some(Act::Timer) => w += part(&zeros(clock::countdown_text(me.timer.left(now)))),
        Some(Act::Stopwatch) => w += part(&zeros(clock::stopwatch_text(me.stopwatch.shown(now)))),
        _ => {}
    }
    // Reserve a readable strip for the marquee. Only shrink the fixed items if they alone would overflow.
    let limit = rest::MAX_W * k;
    let scale = (limit / (w + own.min(64. * k))).min(1.);
    ((w + own).clamp(120. * k, limit), scale, (limit - w * scale).min(own))
}

fn weather_icon(code: u8, day: bool) -> L {
    use rf_win::weather::Condition as C;
    match rf_win::weather::condition(code) {
        C::Clear | C::MainlyClear => if day { L::Sun } else { L::Moon },
        C::PartlyCloudy => if day { L::CloudSun } else { L::CloudMoon },
        C::Overcast | C::Unknown => L::Cloud,
        C::Fog => L::CloudFog,
        C::Drizzle => L::CloudDrizzle,
        C::Rain | C::RainShowers | C::FreezingRain => L::CloudRain,
        C::Snow | C::SnowGrains | C::SnowShowers => L::CloudSnow,
        C::Thunderstorm | C::ThunderstormHail => L::CloudLightning,
    }
}

fn battery_icon(percent: Option<u8>, charging: bool) -> L {
    match percent {
        _ if charging => L::BatteryCharging,
        Some(p) if p <= clock::LOW_PERCENT => L::BatteryLow,
        Some(p) if p < 60 => L::BatteryMedium,
        Some(_) => L::BatteryFull,
        None => L::Battery,
    }
}

/// The clock card, as a phone's clock: a switch at the top (timer, stopwatch, alarms), and below it a half each side. The timer: the
/// picker wheels and Start at the left (while one runs, what is left), the lengths used most at the right. The alarms: the wheels
/// and Add (Save while one is changed) at the left, the alarms with a switch, edit and delete each at the right. The stopwatch:
/// 00:00:00.00 and its laps at the left, start, lap and reset at the right.
fn clock_card(me: &Island, size: Size, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let pad = shape::HOME_PAD * k;
    let gap = shape::HOME_GAP * k;
    let iw = size.w - 2. * pad;
    let half = (iw - gap) / 2.;
    let switch_h = 32. * k;
    let body_h = (size.h - 2. * pad - switch_h - 14. * k).max(60. * k);
    let (left, right) = match me.clock_mode {
        ClockMode::Timer => timer_halves(me, half, body_h, look, now, cx),
        ClockMode::Alarm => alarm_halves(me, half, body_h, look, cx),
        ClockMode::Stopwatch => {
            if me.stopwatch.running() {
                // (hundredths: a frame at the screen's rate while it counts)
                window.request_animation_frame();
            }
            stopwatch_halves(me, half, body_h, look, now, cx)
        }
    };
    v_flex()
        .w(px(size.w))
        .h(px(size.h))
        .p(px(pad))
        .gap(px(14. * k))
        .child(h_flex().h(px(switch_h)).child(clock_switch(me, look, cx)))
        .child(h_flex().h(px(body_h)).gap(px(gap)).child(left.w(px(half)).h(px(body_h))).child(right.w(px(half)).h(px(body_h))))
}

/// The switch at the top of the clock card: Timer, Stopwatch, Alarms in a capsule, the one shown lit.
fn clock_switch(me: &Island, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let mut row = h_flex().p(px(3. * k)).gap(px(2. * k)).rounded_full().bg(look.hover);
    for (i, (mode, text)) in [(ClockMode::Timer, t!("Timer")), (ClockMode::Stopwatch, t!("Stopwatch")), (ClockMode::Alarm, t!("Alarms"))].into_iter().enumerate() {
        let on = me.clock_mode == mode;
        row = row.child(
            div()
                .id(("islet-clock-mode", i))
                .px(px(14. * k))
                .h(px(26. * k))
                .rounded_full()
                .flex()
                .items_center()
                .text_size(px(13. * k))
                .when(on, |d| d.bg(alpha(look.text, 0.16)).font_weight(gpui::FontWeight::SEMIBOLD))
                .when(!on, |d| d.text_color(look.dim).cursor_pointer().hover(|s| s.bg(look.track)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, _, cx| {
                        cx.stop_propagation();
                        me.clock_mode_set(mode, cx);
                    }),
                )
                .child(text.to_string()),
        );
    }
    row
}

/// A picker wheel: wheel `i`'s values going round, the one in the middle row big and bright, those above and below smaller and
/// fading. The mouse wheel turns it a value a notch; a drag turns it under the pointer and it settles on the nearest value.
fn wheel(me: &Island, i: usize, w: f32, row: f32, look: Look, cx: &mut Context<Island>) -> Stateful<Div> {
    let k = me.k;
    let wh = me.wheels[i];
    let base = wh.pos.floor();
    let frac = wh.pos - base;
    let h = row * WHEEL_ROWS;
    let mid = h / 2.;
    let mut col = div().id(("islet-wheel", i)).w(px(w)).h(px(h)).relative().overflow_hidden().cursor(CursorStyle::ResizeUpDown);
    for j in -3i32..=3 {
        let off = j as f32 - frac;
        let d = off.abs();
        if d > WHEEL_ROWS / 2. + 0.5 {
            continue;
        }
        let v = (base as i32 + j).rem_euclid(wh.count);
        let size = (22. - 4. * d.min(2.)) * k;
        col = col.child(
            div()
                .absolute()
                .left_0()
                .top(px(mid + off * row - row / 2.))
                .w(px(w))
                .h(px(row))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(size))
                .when(d < 0.5, |e| e.font_weight(gpui::FontWeight::SEMIBOLD))
                .text_color(alpha(look.text, (1. - 0.36 * d).clamp(0.08, 1.)))
                .child(format!("{v:02}")),
        );
    }
    col.on_scroll(cx.listener(move |me, e: &ScrollEvent, _, cx| {
        let (notches, pixels) = match e.delta {
            ScrollDelta::Lines(p) => (p.y, 0.),
            ScrollDelta::Pixels(p) => (0., f32::from(p.y)),
        };
        me.wheel_scroll(i, notches, pixels, row, cx);
    }))
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(move |me, e: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            me.wheel_press(i, f32::from(e.position.y));
            cx.notify();
        }),
    )
    .on_mouse_move(cx.listener(move |me, e: &MouseMoveEvent, _, cx| {
        if me.wheel_drag.is_some_and(|(d, _, _)| d == i) {
            if e.pressed_button == Some(MouseButton::Left) {
                me.wheel_move(f32::from(e.position.y), row, cx);
            } else {
                me.wheel_release(cx);
            }
        }
    }))
    .on_mouse_up(MouseButton::Left, cx.listener(|me, _, _, cx| me.wheel_release(cx)))
    .on_mouse_up_out(MouseButton::Left, cx.listener(|me, _, _, cx| me.wheel_release(cx)))
}

/// How many rows of a wheel show (the middle one and two above and below).
const WHEEL_ROWS: f32 = 5.;

/// Wheels side by side with a ":" between them, on a band that marks the middle row.
fn wheels(me: &Island, ids: &[usize], w: f32, h: f32, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let row = h / WHEEL_ROWS;
    let col_w = 58. * k;
    let colon = || div().text_size(px(20. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(look.dim).child(":");
    let mut cols = h_flex().h(px(h)).items_center().gap(px(2. * k));
    for (n, &i) in ids.iter().enumerate() {
        if n > 0 {
            cols = cols.child(colon());
        }
        cols = cols.child(wheel(me, i, col_w, row, look, cx));
    }
    div()
        .w(px(w))
        .h(px(h))
        .relative()
        .flex()
        .justify_center()
        .child(div().absolute().left_0().top(px(h / 2. - row / 2.)).w(px(w)).h(px(row)).rounded(px(10. * k)).bg(alpha(look.text, 0.07)))
        .child(cols)
}

/// The timer: the wheels and Start (or, while one is set, what is left with pause / go on and cancel), and the lengths used most.
fn timer_halves(me: &Island, w: f32, h: f32, look: Look, now: u64, cx: &mut Context<Island>) -> (Div, Div) {
    let k = me.k;
    let buttons_h = 30. * k;
    let room = h - buttons_h - 10. * k;
    let left = if me.timer.is_set() {
        let set = clock::countdown_text(me.timer.set_ms);
        v_flex()
            .gap(px(10. * k))
            .child(
                v_flex()
                    .w(px(w))
                    .h(px(room))
                    .items_center()
                    .justify_center()
                    .child(div().text_size(px(38. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(if me.timer.running() { look.effect } else { look.text }).child(clock::countdown_text(me.timer.left(now))))
                    .child(div().text_size(px(12. * k)).text_color(look.dim).child(set)),
            )
            .child(
                h_flex()
                    .w(px(w))
                    .justify_center()
                    .gap(px(8. * k))
                    .child(text_button("islet-timer-go", if me.timer.running() { t!("Pause").to_string() } else { t!("Go on").to_string() }, true, look, k, cx, |me, cx| me.timer_toggle(cx)))
                    .child(text_button("islet-timer-x", t!("Cancel").to_string(), false, look, k, cx, |me, cx| me.timer_clear(cx))),
            )
    } else {
        v_flex().gap(px(10. * k)).child(wheels(me, &WHEEL_TIMER, w, room, look, cx)).child(
            h_flex().w(px(w)).justify_center().child(text_button("islet-timer-start", t!("Start").to_string(), true, look, k, cx, |me, cx| me.timer_from_wheels(cx))),
        )
    };
    let mut chips = h_flex().flex_wrap().gap(px(8. * k));
    for (n, &(ms, _)) in me.timers.iter().take(clock::TOP_TIMERS).enumerate() {
        chips = chips.child(
            div()
                .id(("islet-timer-used", n))
                .px(px(14. * k))
                .h(px(34. * k))
                .rounded_full()
                .bg(look.hover)
                .flex()
                .items_center()
                .text_size(px(15. * k))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|s| s.bg(look.track))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, _, cx| {
                        cx.stop_propagation();
                        me.timer_preset(ms, cx);
                    }),
                )
                .child(clock::countdown_text(ms)),
        );
    }
    let right = v_flex().gap(px(10. * k)).child(div().text_size(px(12. * k)).text_color(look.dim).child(t!("Used most").to_string())).child(chips);
    (left, right)
}

/// The alarms: the wheels with Add (Save and Cancel while one is changed), and every alarm with its switch, edit and delete.
fn alarm_halves(me: &Island, w: f32, h: f32, look: Look, cx: &mut Context<Island>) -> (Div, Div) {
    let k = me.k;
    let buttons_h = 30. * k;
    let room = h - buttons_h - 10. * k;
    let editing = matches!(me.alarm_edit, Some((Some(_), _, _)));
    let mut buttons = h_flex().w(px(w)).justify_center().gap(px(8. * k));
    if editing {
        buttons = buttons
            .child(text_button("islet-alarm-save", t!("Save").to_string(), true, look, k, cx, |me, cx| me.alarm_save(cx)))
            .child(text_button("islet-alarm-cancel", t!("Cancel").to_string(), false, look, k, cx, |me, cx| me.alarm_cancel(cx)));
    } else {
        let room_left = me.alarms.len() < clock::MAX_ALARMS;
        buttons = buttons.child(text_button("islet-alarm-add", t!("Add").to_string(), room_left, look, k, cx, |me, cx| me.alarm_save(cx)).when(!room_left, |d| d.opacity(0.5)));
    }
    let left = v_flex().gap(px(10. * k)).child(wheels(me, &WHEEL_ALARM, w, room, look, cx)).child(buttons);
    let right = if me.alarms.is_empty() {
        v_flex().items_center().justify_center().child(div().text_size(px(13. * k)).text_color(look.dim).child(t!("None yet").to_string()))
    } else {
        let mut list = v_flex().id("islet-alarms").size_full().overflow_y_scroll().gap(px(4. * k));
        let b = 28. * k;
        for (i, a) in me.alarms.iter().enumerate() {
            let on = a.on;
            let changing = me.alarm_edit.is_some_and(|(e, _, _)| e == Some(i));
            list = list.child(
                h_flex()
                    .flex_shrink_0()
                    .h(px(40. * k))
                    .px(px(10. * k))
                    .gap(px(6. * k))
                    .items_center()
                    .rounded(px(12. * k))
                    .when(changing, |d| d.bg(alpha(look.effect, 0.18)))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(19. * k))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .when(!on, |d| d.text_color(alpha(look.text, 0.4)))
                            .child(a.text()),
                    )
                    .child(toggle(("islet-alarm-on", i), on, look, k, cx, move |me, cx| me.alarm_toggle(i, cx)))
                    .child(button_i(("islet-alarm-edit", i), L::Pencil, b, look, cx, move |me, cx| me.alarm_open(i, cx)))
                    .child(button_i(("islet-alarm-del", i), L::Trash, b, look, cx, move |me, cx| me.alarm_delete(i, cx))),
            );
        }
        v_flex().child(list)
    };
    (left, right)
}

/// A small on / off switch (an alarm's).
fn toggle(id: (&'static str, usize), on: bool, look: Look, k: f32, cx: &mut Context<Island>, f: impl Fn(&mut Island, &mut Context<Island>) + 'static) -> Stateful<Div> {
    let (w, h, knob) = (34. * k, 20. * k, 16. * k);
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(w))
        .h(px(h))
        .relative()
        .rounded_full()
        .cursor_pointer()
        .bg(if on { look.effect } else { look.track })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _, _, cx| {
                cx.stop_propagation();
                f(me, cx);
            }),
        )
        .child(div().absolute().top(px((h - knob) / 2.)).left(px(if on { w - knob - 2. * k } else { 2. * k })).size(px(knob)).rounded_full().bg(gpui::white()))
}

/// The stopwatch: 00:00:00.00 (it is only read) and its last laps, and start / pause, lap and reset.
fn stopwatch_halves(me: &Island, w: f32, _h: f32, look: Look, now: u64, cx: &mut Context<Island>) -> (Div, Div) {
    let k = me.k;
    let running = me.stopwatch.running();
    let mut laps = v_flex().gap(px(2. * k));
    for (i, at) in me.laps.iter().enumerate().rev().take(3) {
        let before = if i > 0 { me.laps[i - 1] } else { 0 };
        laps = laps.child(
            h_flex()
                .w(px(w * 0.8))
                .justify_between()
                .text_size(px(12. * k))
                .text_color(look.dim)
                .child(format!("{} {}", t!("Lap"), i + 1))
                .child(clock::stopwatch_full(at.saturating_sub(before))),
        );
    }
    let left = v_flex()
        .items_center()
        .justify_center()
        .gap(px(10. * k))
        .child(div().text_size(px(34. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(if running { look.effect } else { look.text }).child(clock::stopwatch_full(me.stopwatch.shown(now))))
        .child(laps);
    let right = h_flex()
        .items_center()
        .justify_center()
        .gap(px(14. * k))
        .child(round_icon("islet-watch-lap", L::Flag, 44. * k, running, false, look, cx, |me, cx| me.stopwatch_lap(cx)))
        .child(round_icon("islet-watch-go", if running { L::Pause } else { L::Play }, 56. * k, true, true, look, cx, |me, cx| me.stopwatch_toggle(cx)))
        .child(round_icon("islet-watch-x", L::TimerReset, 44. * k, me.stopwatch.is_used(), false, look, cx, |me, cx| me.stopwatch_clear(cx)));
    (left, right)
}

/// A round button with an icon: `main` filled with the effect colour; a button that cannot be used now is faded and does nothing.
#[allow(clippy::too_many_arguments)]
fn round_icon(id: &'static str, icon: L, d: f32, enabled: bool, main: bool, look: Look, cx: &mut Context<Island>, on: impl Fn(&mut Island, &mut Context<Island>) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .size(px(d))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .when(main, |e| e.bg(look.effect).text_color(gpui::white()))
        .when(!main, |e| e.bg(look.hover))
        .when(!enabled, |e| e.opacity(0.4))
        .when(enabled, |e| e.cursor_pointer().hover(move |s| if main { s.opacity(0.85) } else { s.bg(look.track) }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _, _, cx| {
                cx.stop_propagation();
                if enabled {
                    on(me, cx);
                    cx.notify();
                }
            }),
        )
        .child(Icon::new(icon).size(px(d * 0.42)))
}

fn batteries_tab(me: &Island, size: Size, look: Look) -> Div {
    let k = me.k;
    if !me.battery.present && (!me.s.device_batteries || me.bt_batteries.is_empty()) {
        return quiet(k, size.w, size.h, look, t!("No battery information available."));
    }

    let row = |icon: L, name: String, percent: Option<u8>| {
        h_flex()
            .h(px(32. * k))
            .flex_shrink_0()
            .items_center()
            .gap(px(8. * k))
            .text_size(px(14. * k))
            .child(Icon::new(icon).size(px(17. * k)).text_color(look.dim))
            .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(name))
            .child(div().flex_shrink_0().font_weight(gpui::FontWeight::SEMIBOLD).child(percent.map_or_else(|| "–".to_string(), |p| format!("{p}%"))))
    };
    let mut list = v_flex().id("islet-batteries").size_full().overflow_y_scroll().gap(px(3. * k));
    if me.battery.present {
        list = list.child(row(battery_icon(me.battery.percent, me.battery.charging), t!("This PC").to_string(), me.battery.percent));
    }
    if me.s.device_batteries {
        for (name, percent) in &me.bt_batteries {
            list = list.child(row(L::Bluetooth, name.clone(), Some(*percent)));
        }
    }
    v_flex().w(px(size.w)).h(px(size.h)).px(px(shape::HOME_PAD * k)).py(px(12. * k)).child(list)
}

/// A notice: the timer ran out (it chimes until clicked), or a battery is low.
fn notice(me: &Island, size: Size, look: Look, now: u64, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    match &me.notice {
        Some(Notice::Shot(p)) => return shot_card(me, size, p.clone(), look, cx),
        Some(Notice::Recorded(r)) => return recorded_card(me, size, r.clone(), look, cx),
        _ => {}
    }
    let (icon, title, detail, color) = match &me.notice {
        Some(Notice::TimerDone) => (L::AlarmClock, t!("Time is up").to_string(), t!("Click to stop").to_string(), look.effect),
        Some(Notice::Link { wifi, name, up }) => (
            match (wifi, up) {
                (true, true) => L::Wifi,
                (true, false) => L::WifiOff,
                (false, true) => L::Bluetooth,
                (false, false) => L::BluetoothOff,
            },
            name.clone(),
            if *up { t!("Connected") } else { t!("Disconnected") }.to_string(),
            if *up { look.effect } else { look.dim },
        ),
        Some(Notice::Reminder { title, .. }) => (L::BellRing, title.clone(), t!("Reminder · click when done").to_string(), look.effect),
        Some(Notice::Alarm(time)) => (L::AlarmClock, format!("{} {time}", t!("Alarm")), t!("Click to stop").to_string(), look.effect),
        Some(Notice::LowBattery(name, p)) => (
            L::BatteryLow,
            match name {
                Some(n) => format!("{n}: {p}%"),
                None => format!("{}: {p}%", t!("This PC")),
            },
            t!("Low battery").to_string(),
            gpui_kit::rgb(0xFF453A).into(),
        ),
        Some(Notice::Download { name, ok, .. }) => (
            if *ok { L::CircleCheck } else { L::TriangleAlert },
            name.clone(),
            if *ok { t!("Downloaded") } else { t!("The download failed") }.to_string(),
            if *ok { gpui_kit::rgb(0x30D158).into() } else { gpui_kit::rgb(0xFF453A).into() },
        ),
        Some(Notice::Tool { title, result }) => match result {
            Ok(files) => (
                L::CircleCheck,
                files.first().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                if files.len() > 1 { format!("{title} · {} {}", files.len(), t!("files")) } else { format!("{} · {title}", t!("Done")) },
                gpui_kit::rgb(0x30D158).into(),
            ),
            Err(e) => (L::TriangleAlert, title.clone(), e.clone(), gpui_kit::rgb(0xFF453A).into()),
        },
        Some(Notice::Shot(_) | Notice::Recorded(_)) | None => (L::Bell, String::new(), String::new(), look.text),
    };
    let file_result = me.notice.as_ref().is_some_and(Notice::has_file_actions);
    // the timer's bell swings while it rings
    let rings = me.notice.as_ref().is_some_and(Notice::rings);
    let swing = if rings { 0.6 + 0.4 * ((now as f32 / 180.0).sin().abs()) } else { 1.0 };
    let out = h_flex()
        .w(px(size.w))
        .h(px(if file_result { 44. * k } else { size.h }))
        .px(px(18. * k))
        .gap(px(12. * k))
        .items_center()
        .child(div().size(px(36. * k)).flex_shrink_0().rounded_full().bg(alpha(color, 0.18)).flex().items_center().justify_center().child(Icon::new(icon).size(px(20. * k)).text_color(alpha(color, swing))))
        .child(
            v_flex()
                .flex_1().min_w_0().overflow_hidden()
                .child(div().w_full().text_size(px(15. * k)).line_height(px(20. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(title))
                .child(div().w_full().text_size(px(12. * k)).line_height(px(17. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(detail)),
        );
    let with_actions = |header: Div, actions: Div| {
        v_flex().w(px(size.w)).h(px(size.h)).justify_center().gap(px(8. * k)).overflow_hidden()
            .child(header).child(actions)
    };
    let actions = || h_flex().w_full().px(px(18. * k)).gap(px(8. * k)).justify_end().items_center();
    if let Some(Notice::Download { path: Some(path), ok: true, .. }) = &me.notice {
        let (open, show) = (path.clone(), path.clone());
        return with_actions(out, actions()
            .child(text_button("islet-dl-open", t!("Open").to_string(), false, look, k, cx, move |me, cx| me.open_download(open.clone(), cx)))
            .child(text_button("islet-dl-show", t!("Show").to_string(), true, look, k, cx, move |me, cx| me.show_download(show.clone(), cx))));
    }
    if let Some(Notice::Tool { result: Ok(files), .. }) = &me.notice
        && let Some(first) = files.first()
    {
        let (open, show, send) = (first.clone(), first.clone(), files.clone());
        return with_actions(out, actions()
            .child(text_button("islet-tool-open", t!("Open").to_string(), false, look, k, cx, move |me, cx| me.open_download(open.clone(), cx)))
            .child(text_button("islet-tool-show", t!("Show").to_string(), false, look, k, cx, move |me, cx| me.show_download(show.clone(), cx)))
            .child(text_button("islet-tool-send", t!("Send").to_string(), true, look, k, cx, move |me, cx| me.dropped(send.clone(), cx))));
    }
    let reminder = matches!(me.notice, Some(Notice::Reminder { .. }));
    if !rings && !reminder {
        return out;
    }
    // a ringing timer or alarm: snooze (five more minutes) or stop; a reminder: snooze (ten minutes) or done
    let later = if reminder { super::notes::SNOOZE_MS as u64 / 60_000 } else { clock::SNOOZE_MIN };
    out.child(div().flex_1())
        .child(chip(("islet-snooze", 0), format!("{} +{later}m", t!("Snooze")), look, k, cx, |me, cx| me.snooze(cx)))
        .child(button("islet-ring-x", L::X, 28. * k, true, look, cx, |me, cx| me.dismiss_notice(cx)))
}

fn flash_bar_width(w: f32, icon: f32, label: f32, k: f32) -> f32 {
    (w - 48. * k - icon - label).max(0.)
}

#[cfg(test)]
mod idle_tests {
    use super::{battery_label, flash_bar_width};

    #[test]
    fn the_percentage_is_separate_from_the_truncated_device_name() {
        assert_eq!(battery_label("38%"), ("", "38%"));
        assert_eq!(battery_label("My Bluetooth Headphones 100%"), ("My Bluetooth Headphones", "100%"));
    }

    #[test]
    fn both_level_bars_use_the_space_between_the_icon_and_percentage() {
        for k in [0.8, 1., 1.15] {
            let w = flash_bar_width(260. * k, 16. * k, 32. * k, k);
            assert!((w - 164. * k).abs() < 0.01);
        }
        assert_eq!(flash_bar_width(80., 16., 32., 1.), 0.);
    }
}

/// The pill for a quick alert: a symbol, a bar when it has one, and the words or the percent.
fn flash_pill(me: &Island, size: Size, look: Look, now: u64, window: &Window) -> Div {
    use crate::flash::{Flash, bar_fraction};
    let Some(f) = me.flash_now(now) else { return div() };
    let k = me.k;
    let fs = size.h * 0.36;
    let (icon, text) = match f {
        Flash::Language(code) => (L::Keyboard, code.clone()),
        Flash::Ejected(letter) => (L::Usb, t!("Safe to remove {drive}").replace("{drive}", &format!("{letter}:"))),
        Flash::Volume { muted: true, .. } => (L::VolumeX, t!("Muted").to_string()),
        Flash::Volume { percent, .. } => (if *percent == 0 { L::VolumeX } else if *percent < 34 { L::Volume1 } else { L::Volume2 }, format!("{percent}%")),
        Flash::Brightness { percent } => (L::Sun, format!("{percent}%")),
        Flash::BrightnessUnsupported => (L::Sun, t!("This display cannot change its brightness").to_string()),
        Flash::Headset { name, battery } => (L::Headphones, battery.map_or_else(|| name.clone(), |b| format!("{name}  {b}%"))),
        Flash::Charger { plugged, percent } => (
            if *plugged { L::BatteryCharging } else { L::Battery },
            format!("{}{}", if *plugged { t!("Charging") } else { t!("Unplugged") }, percent.map_or(String::new(), |p| format!("  {p}%"))),
        ),
    };
    let fraction = bar_fraction(f);
    let available = size.w - 40. * k - fs * 1.25;
    let width = text_width(window, &text, fs, true).min(available);
    // Two 16 px margins and two 8 px gaps, with room for the widest percentage.
    let bar = fraction.map(|x| {
        let label = text_width(window, "100%", fs, true).max(width);
        (flash_bar_width(size.w, fs * 1.25, label, k), x)
    });
    h_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(8. * k))
        .text_size(px(fs))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(look.text)
        .child(Icon::new(icon).size(px(fs * 1.25)).text_color(look.effect))
        .when_some(bar, |d, (w, x)| d.child(thin_bar(w, x, k, look)))
        .child(marquee(window, &text, width, fs, true, look.text, now))
}

/// "Copied" on the pill for a moment after a copy (never what was copied).
fn copied_pill(me: &Island, look: Look) -> Div {
    let k = me.k;
    h_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(8. * k))
        .text_size(px(13. * k))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(Icon::new(L::Check).size(px(15. * k)).text_color(gpui_kit::rgb(0x30D158)))
        .child(t!("Copied"))
        .text_color(look.text)
}

/// The clock card with its tabs: the clock, the clipboard's history, the notes.
#[allow(clippy::too_many_arguments)]
/// The Home tab's measures (logical px at 100 %): the music card's width, a card's padding (the island's padding and the gap between
/// cards: `shape::HOME_PAD`, `shape::HOME_GAP`).
const MUSIC_W: f32 = 264.;
const CARD_PAD: f32 = 20.;

/// The clock card and the big island under the row of tabs and buttons (drawn once over all of them by [`island`]): the open tab.
#[allow(clippy::too_many_arguments)]
fn hub(me: &Island, tab: Tab, size: Size, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let head_h = shape::HEAD_H * k;
    let body = Size { h: size.h - head_h, ..size };
    let inner = match tab {
        Tab::Home => home_tab(me, body, look, now, window, cx),
        Tab::Clock => clock_card(me, body, look, now, window, cx),
        Tab::Batteries => batteries_tab(me, body, look),
        Tab::Clipboard => clipboard_tab(me, body, look, cx),
        Tab::Notes => notes_tab(me, body, look, cx),
    };
    v_flex().w(px(size.w)).h(px(size.h)).child(div().h(px(head_h)).flex_shrink_0()).child(inner)
}

/// The row at the top, as Islet's: the tabs in a capsule at the left (the open one with its name), round buttons at the right (a
/// phone's QR code, a screenshot, a recording, Settings › Islet).
fn header(me: &Island, width: f32, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let (top, row, chip, button) = (shape::HEAD_TOP, shape::HEAD_ROW, 32., 36.);
    let glass = alpha(look.text, 0.07);
    let mut tabs = h_flex().h(px(row * k)).p(px(3. * k)).gap(px(2. * k)).items_center().rounded_full().bg(glass);
    let list = [
        (Tab::Home, t!("Home"), L::House),
        (Tab::Clipboard, t!("Clipboard"), L::ClipboardList),
        (Tab::Notes, t!("Notes"), L::StickyNote),
        (Tab::Clock, t!("Clock"), L::AlarmClock),
        (Tab::Batteries, t!("Device batteries"), L::Battery),
    ];
    for (i, (tab, label, icon)) in list.into_iter().enumerate() {
        let on = me.tab == tab;
        tabs = tabs.child(
            h_flex()
                .id(("islet-tab", i))
                .h(px(chip * k))
                .min_w(px(chip * k))
                .px(px(if on { 12. } else { 0. } * k))
                .gap(px(6. * k))
                .items_center()
                .justify_center()
                .rounded_full()
                .text_size(px(14. * k))
                .when(on, |d| d.bg(alpha(look.text, 0.12)).text_color(look.text).font_weight(gpui::FontWeight::SEMIBOLD))
                .when(!on, |d| d.text_color(look.dim).cursor_pointer().hover(|s| s.bg(look.hover)))
                .child(Icon::new(icon).size(px(17. * k)))
                .when(on, |d| d.child(label))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, _, cx| {
                        cx.stop_propagation();
                        me.set_tab(tab, cx);
                    }),
                ),
        );
    }
    let d = button * k;
    let mut right = h_flex().flex_shrink_0().gap(px(10. * k)).items_center();
    // (a phone without Islet sends files here through its browser: the QR code)
    right = right.child(round("islet-phone-receive", L::Smartphone, glass, look.text, d, cx, |me, cx| me.phone_receive(cx)));
    if me.s.screenshot {
        right = right.child(round("islet-shoot", L::Camera, glass, look.text, d, cx, |me, cx| me.shoot(cx)));
    }
    if me.s.recording {
        right = right.child(round("islet-record", L::Video, glass, look.text, d, cx, |me, cx| me.record_setup(cx)));
    }
    right = right.child(round("islet-tools", L::Briefcase, glass, look.text, d, cx, |me, cx| me.open_tools(None, Vec::new(), cx)));
    right = right.child(round("islet-settings", L::Settings, glass, look.text, d, cx, |me, cx| me.open_settings(cx)));
    h_flex()
        .w(px(width))
        .pt(px(top * k))
        .px(px(shape::HOME_PAD * k))
        .items_center()
        .child(tabs.flex_shrink_0())
        .child(div().flex_1())
        .child(right)
}

/// Islet's "Trang chủ": the music card at the left (the app shortcuts under it), the weather or the lyrics at the right.
fn home_tab(me: &Island, size: Size, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let card_h = shape::HOME_CARD_H * k;
    let music_w = MUSIC_W * k;
    let side_w = size.w - 2. * shape::HOME_PAD * k - music_w - shape::HOME_GAP * k;
    let mut left = v_flex().w(px(music_w)).gap(px(shape::HOME_GAP * k)).child(music_card(me, music_w, card_h, look, now, window, cx));
    if !me.s.home_apps.is_empty() {
        left = left.child(app_row(me, look, cx));
    }
    h_flex()
        .w(px(size.w))
        .px(px(shape::HOME_PAD * k))
        .gap(px(shape::HOME_GAP * k))
        .items_start()
        .child(left)
        .child(side_card(me, side_w, card_h, look, window, cx))
}

/// A card's fill on the island.
fn card_fill(look: Look) -> Hsla {
    alpha(look.text, 0.06)
}

/// The music card: the cover, the song, its bar, and −10 s, previous, play, next, +10 s. With nothing playing it still
/// shows, and play goes on with the last song.
#[allow(clippy::too_many_arguments)]
fn music_card(me: &Island, w: f32, h: f32, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let pad = CARD_PAD * k;
    let iw = w - 2. * pad;
    let art = 88. * k;
    let text_w = iw - art - 14. * k;
    let since = now.saturating_sub(me.track_since);
    let m = me.snap.session.as_ref().filter(|_| me.has_music());
    let (title, artist) = match &m {
        Some(m) => (m.title.clone(), m.artist.clone()),
        None => (t!("No music").to_string(), t!("Press play to go on with the last song").to_string()),
    };
    let head = h_flex()
        .w(px(iw))
        .gap(px(14. * k))
        .items_center()
        .child(art_box(me, art, 18. * k, look, now, true))
        .child(
            v_flex()
                .w(px(text_w))
                .gap(px(4. * k))
                .child(marquee(window, &title, text_w, 17. * k, true, look.text, since))
                .child(marquee(window, &artist, text_w, 13. * k, false, look.dim, since)),
        );
    let playing = m.is_some_and(|m| m.playing);
    let can = |f: fn(&media::MediaSession) -> bool| m.is_some_and(f);
    let seek = me.position().is_some();
    // The same buttons as the music card the first click opens (`player`): one look for the music controls everywhere.
    // Play stays live with nothing playing, since it goes on with the last song.
    let b = 34. * k;
    let controls = h_flex()
        .w(px(iw))
        .h(px(40. * k))
        .justify_center()
        .items_center()
        .gap(px(8. * k))
        .child(button("islet-home-back10", L::RotateCcw, b, seek, look, cx, |me, _| me.jump(-10_000)))
        .child(button("islet-home-prev", L::SkipBack, b, can(|m| m.can_previous), look, cx, |me, _| me.transport(Transport::Previous)))
        .child(button("islet-home-play", if playing { L::Pause } else { L::Play }, 40. * k, true, look, cx, |me, _| me.home_play()))
        .child(button("islet-home-next", L::SkipForward, b, can(|m| m.can_next), look, cx, |me, _| me.transport(Transport::Next)))
        .child(button("islet-home-fwd10", L::RotateCw, b, seek, look, cx, |me, _| me.jump(10_000)));
    let mut col = v_flex().w(px(w)).h(px(h)).p(px(pad)).rounded(px(24. * k)).bg(card_fill(look)).child(head).child(div().flex_1());
    if me.position().is_some_and(|(_, len)| len > 0) {
        col = col.child(progress(me, iw, look, cx)).child(div().h(px(6. * k)));
    }
    col.child(controls)
}

/// The shortcuts under the music card (Settings › Islet › Home): a click starts the app.
fn app_row(me: &Island, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let d = 44. * k;
    let mut row = h_flex().w(px(MUSIC_W * k)).h(px(64. * k)).px(px(10. * k)).gap(px(10. * k)).items_center().rounded(px(22. * k)).bg(card_fill(look));
    for (i, path) in me.s.home_apps.iter().enumerate() {
        let name = std::path::Path::new(path).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let face = match me.app_icons.get(path).cloned().flatten() {
            Some(icon) => gpui_kit::img(icon).size(px(d)).rounded(px(12. * k)).into_any_element(),
            None => div()
                .size(px(d))
                .rounded(px(12. * k))
                .bg(alpha(look.text, 0.12))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(18. * k))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(look.text)
                .child(name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default())
                .into_any_element(),
        };
        let path = path.clone();
        row = row.child(
            div()
                .id(("islet-home-app", i))
                .flex_shrink_0()
                .cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .child(face)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, _, cx| {
                        cx.stop_propagation();
                        me.launch_app(path.clone());
                    }),
                ),
        );
    }
    row
}

/// The right card: its title, the switch between the weather and the lyrics, then the one chosen.
fn side_card(me: &Island, w: f32, h: f32, look: Look, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let pad = CARD_PAD * k;
    let iw = w - 2. * pad;
    let weather = me.side == Side::Weather;
    let (title, icon) = if weather { (t!("Weather"), L::CloudSun) } else { (t!("Lyrics"), L::ScrollText) };
    let mut seg = h_flex().h(px(30. * k)).p(px(3. * k)).gap(px(2. * k)).rounded_full().bg(alpha(look.text, 0.07));
    for (i, (side, label)) in [(Side::Weather, t!("Weather")), (Side::Lyrics, t!("Lyrics"))].into_iter().enumerate() {
        let on = me.side == side;
        seg = seg.child(
            div()
                .id(("islet-side", i))
                .h(px(24. * k))
                .px(px(12. * k))
                .flex()
                .items_center()
                .rounded_full()
                .text_size(px(12. * k))
                .when(on, |d| d.bg(alpha(look.text, 0.14)).text_color(look.text).font_weight(gpui::FontWeight::SEMIBOLD))
                .when(!on, |d| d.text_color(look.dim).cursor_pointer().hover(|s| s.bg(look.hover)))
                .child(label)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, _, cx| {
                        cx.stop_propagation();
                        me.side = side;
                        cx.notify();
                    }),
                ),
        );
    }
    let head = h_flex()
        .w(px(iw))
        .h(px(30. * k))
        .items_center()
        .gap(px(8. * k))
        .child(Icon::new(icon).size(px(17. * k)).text_color(look.text))
        .child(div().text_size(px(15. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(look.text).child(title))
        .child(div().flex_1())
        .child(seg);
    let rest_h = h - 2. * pad - 30. * k - 12. * k;
    let body = if weather {
        weather_body(me, iw, rest_h, look, cx)
    } else if me.has_music() {
        lyrics_view(me, iw, rest_h, look)
    } else {
        quiet(k, iw, rest_h, look, t!("The lyrics show here while a song plays."))
    };
    let _ = window;
    v_flex().w(px(w)).h(px(h)).p(px(pad)).gap(px(12. * k)).rounded(px(24. * k)).bg(card_fill(look)).child(head).child(body)
}

/// A line in the middle of an empty part.
fn quiet(k: f32, w: f32, h: f32, look: Look, text: &str) -> Div {
    v_flex().w(px(w)).h(px(h)).items_center().justify_center().text_size(px(13. * k)).text_color(look.dim).child(text.to_string())
}

/// The day's short name in the forecast: today, then the day of the week.
fn day_label(i: usize, day: &rf_win::weather::Day) -> &'static str {
    if i == 0 {
        return t!("Today");
    }
    match day.weekday() {
        Some(0) => t!("Sun"),
        Some(1) => t!("Mon"),
        Some(2) => t!("Tue"),
        Some(3) => t!("Wed"),
        Some(4) => t!("Thu"),
        Some(5) => t!("Fri"),
        Some(6) => t!("Sat"),
        _ => "",
    }
}

/// The weather as Islet's home shows it: the place (a click changes the city) and a refresh, the condition and how it feels, the
/// temperature big, seven days, then the day's range, the humidity and the wind.
fn weather_body(me: &Island, w: f32, h: f32, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    if !me.s.home_weather {
        return quiet(k, w, h, look, t!("The weather is off (Settings › Islet › Home tab)."));
    }
    let refresh = {
        let busy = me.weather_busy;
        div()
            .id("islet-weather-refresh")
            .flex_shrink_0()
            .size(px(26. * k))
            .rounded_full()
            .bg(alpha(look.text, 0.08))
            .flex()
            .items_center()
            .justify_center()
            .when(!busy, |d| d.cursor_pointer().hover(|s| s.bg(look.hover)))
            .child(Icon::new(L::RotateCw).size(px(13. * k)).text_color(if busy { look.dim } else { look.text }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|me, _, _, cx| {
                    cx.stop_propagation();
                    me.refresh_weather(cx);
                }),
            )
    };
    let Some(o) = me.weather else {
        let text = if me.weather_busy { t!("Getting the weather…") } else { t!("No weather yet: set a city in Settings › Dock, or let Windows share the location.") };
        return v_flex()
            .w(px(w))
            .h(px(h))
            .items_center()
            .justify_center()
            .gap(px(10. * k))
            .child(div().text_size(px(13. * k)).text_color(look.dim).text_center().child(text))
            .child(h_flex().gap(px(8. * k)).child(chip(("islet-weather-city", 0), t!("Choose a city").to_string(), look, k, cx, |me, cx| me.open_weather_settings(cx))).child(refresh));
    };
    let more = me.weather_more.clone().unwrap_or_default();
    let city = me.weather_args.0.trim().to_string();
    let place = if me.weather_here || city.is_empty() { t!("Where you are").to_string() } else { city };
    let place_row = h_flex()
        .h(px(26. * k))
        .gap(px(8. * k))
        .items_center()
        .child(Icon::new(L::MapPin).size(px(15. * k)).text_color(gpui_kit::rgb(0x4aa3ff)))
        .child(div().min_w_0().max_w(px(96. * k)).whitespace_nowrap().overflow_hidden().text_ellipsis().text_size(px(15. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(look.text).child(place))
        .child(chip(("islet-weather-city", 1), t!("Change").to_string(), look, k, cx, |me, cx| me.open_weather_settings(cx)))
        .child(refresh);
    let condition = crate::ui::weather_code_label(o.code).unwrap_or_default();
    let feels = more.feels_c.map(|f| format!("{} {}C", t!("Feels like"), rf_win::weather::temperature_text(f))).unwrap_or_default();
    let top = h_flex()
        .w(px(w))
        .items_center()
        .child(
            v_flex()
                .flex_1()
                .gap(px(2. * k))
                .child(place_row)
                .child(div().h(px(2. * k)))
                .child(div().text_size(px(16. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(look.text).child(condition))
                .child(div().text_size(px(12. * k)).text_color(look.dim).child(feels)),
        )
        .child(
            h_flex()
                .gap(px(8. * k))
                .items_center()
                .child(Icon::new(weather_icon(o.code, o.is_day)).size(px(40. * k)).text_color(look.text))
                .child(div().text_size(px(36. * k)).font_weight(gpui::FontWeight::BOLD).text_color(look.text).child(o.text())),
        );
    let mut days = h_flex().w(px(w)).justify_between();
    let col_w = w / 7.;
    for (i, d) in more.days.iter().take(7).enumerate() {
        days = days.child(
            v_flex()
                .w(px(col_w))
                .items_center()
                .gap(px(3. * k))
                .child(div().text_size(px(12. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(look.text).child(day_label(i, d)))
                .child(Icon::new(weather_icon(d.code, true)).size(px(16. * k)).text_color(look.text))
                .child(
                    h_flex()
                        .gap(px(3. * k))
                        .text_size(px(11. * k))
                        .child(div().font_weight(gpui::FontWeight::SEMIBOLD).text_color(look.text).child(rf_win::weather::temperature_text(d.max_c)))
                        .child(div().text_color(look.dim).child(rf_win::weather::temperature_text(d.min_c))),
                ),
        );
    }
    // (no frames: the words are what is read; a thin line above sets them off from the days)
    let tile_w = w / 3.;
    let tile = |label: &'static str, value: String| {
        v_flex()
            .w(px(tile_w))
            .gap(px(1. * k))
            .child(div().text_size(px(11. * k)).text_color(look.dim).child(label))
            .child(div().text_size(px(14. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(look.text).whitespace_nowrap().child(value))
    };
    let dash = || "–".to_string();
    let range = more.days.first().map(|d| format!("{} / {}", rf_win::weather::temperature_text(d.min_c), rf_win::weather::temperature_text(d.max_c))).unwrap_or_else(dash);
    let humidity = more.humidity.map(|h| format!("{h}%")).unwrap_or_else(dash);
    let wind = more.wind_kmh.map(|v| format!("{} km/h", v.round() as i32)).unwrap_or_else(dash);
    let tiles = h_flex().w(px(w)).pt(px(6. * k)).border_t_1().border_color(alpha(look.text, 0.10)).child(tile(t!("Range"), range)).child(tile(t!("Humidity"), humidity)).child(tile(t!("Wind"), wind));
    v_flex().w(px(w)).h(px(h)).pb(px(4. * k)).gap(px(6. * k)).child(top).when(!more.days.is_empty(), |d| d.child(days)).child(div().flex_1()).child(tiles)
}

/// A small icon button in a row.
fn row_button(id: (&'static str, usize), icon: L, color: Hsla, look: Look, k: f32, cx: &mut Context<Island>, on: impl Fn(&mut Island, &mut Context<Island>) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .size(px(24. * k))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(look.track))
        .child(Icon::new(icon).size(px(13. * k)).text_color(color))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _, _, cx| {
                cx.stop_propagation();
                on(me, cx);
            }),
        )
}

/// What a clip looks like in a row: its icon (or the picture) and a line of text.
fn clip_face(me: &Island, content: &Content, look: Look, k: f32) -> (AnyElement, String) {
    match content {
        Content::Text(t) => (Icon::new(L::Type).size(px(15. * k)).text_color(look.dim).into_any_element(), clips::one_line(t, 80)),
        Content::Files(f) => {
            let names: Vec<&str> = f.iter().filter_map(|p| p.file_name().and_then(|n| n.to_str())).collect();
            (Icon::new(L::Files).size(px(15. * k)).text_color(look.dim).into_any_element(), super::share::names_line(&names, 2))
        }
        Content::Picture { key, .. } => {
            let face = match me.pictures.get(key) {
                Some(p) => img(p.clone()).w(px(28. * k)).h(px(20. * k)).rounded(px(4. * k)).object_fit(ObjectFit::Cover).into_any_element(),
                None => Icon::new(L::Image).size(px(15. * k)).text_color(look.dim).into_any_element(),
            };
            (face, t!("Picture").to_string())
        }
    }
}

/// The folders (shown when there are some): all, or one of them, for the Notes and Clipboard tabs alike.
fn folder_row(me: &Island, iw: f32, look: Look, cx: &mut Context<Island>) -> Option<Div> {
    if me.folders.list.is_empty() {
        return None;
    }
    let k = me.k;
    let lit = |d: Stateful<Div>, on: bool| if on { d.bg(alpha(look.effect, 0.25)).text_color(look.effect) } else { d };
    let mut row = h_flex().id("islet-folders").w(px(iw)).h(px(28. * k)).flex_shrink_0().gap(px(4. * k)).items_center().overflow_x_scroll();
    row = row.child(lit(chip(("islet-folder-all", 0), t!("All").to_string(), look, k, cx, |me, cx| me.set_folder_filter(None, cx)), me.folder_filter.is_none()));
    for (i, f) in me.folders.list.iter().enumerate() {
        let id = f.id;
        row = row.child(lit(chip(("islet-folder", i), f.name.clone(), look, k, cx, move |me, cx| me.set_folder_filter(Some(id), cx)), me.folder_filter == Some(id)).flex_shrink_0());
    }
    Some(h_flex().child(row))
}

/// The clipboard's history: a click copies a row again; pin, remove; clear what is not pinned.
fn clipboard_tab(me: &Island, size: Size, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let pad = 20. * k;
    let iw = size.w - 2. * pad;
    let items: Vec<&super::clips::Clip> = me.clips.items().into_iter().filter(|c| me.folder_filter.is_none() || c.folder == me.folder_filter).collect();
    let folders = folder_row(me, iw, look, cx);
    let folders_h = if folders.is_some() { 28. * k } else { 0. };
    if !me.s.clipboard {
        return v_flex().w(px(size.w)).h(px(size.h)).items_center().justify_center().text_size(px(12. * k)).text_color(look.dim).child(t!("The clipboard history is off in Settings › Islet."));
    }
    let head = h_flex()
        .w(px(iw))
        .h(px(26. * k))
        .items_center()
        .justify_between()
        .text_size(px(11. * k))
        .text_color(look.dim)
        .child(format!("{} · {}", t!("Recent copies"), items.len()))
        .when(items.iter().any(|c| !c.pinned), |d| d.child(chip(("islet-clips-clear", 0), t!("Clear").to_string(), look, k, cx, |me, cx| me.clear_clips(cx))));
    let mut list = v_flex().id("islet-clips").w(px(iw)).h(px(size.h - 26. * k - 16. * k - folders_h)).overflow_y_scroll().gap(px(3. * k));
    if items.is_empty() {
        list = list.child(div().pt(px(40. * k)).w_full().flex().justify_center().text_size(px(12. * k)).text_color(look.dim).child(t!("Copy something: it shows here.")));
    }
    for (i, c) in items.iter().enumerate() {
        let id = c.id;
        let (face, line) = clip_face(me, &c.content, look, k);
        let can_pin = !c.content.is_picture();
        list = list.child(
            h_flex()
                .id(("islet-clip", i))
                .w(px(iw))
                .h(px(32. * k))
                .flex_shrink_0()
                .px(px(8. * k))
                .gap(px(8. * k))
                .items_center()
                .rounded(px(10. * k))
                .cursor_pointer()
                .hover(|s| s.bg(look.hover))
                .child(div().w(px(28. * k)).flex().justify_center().child(face))
                .child(div().flex_1().min_w_0().text_size(px(12. * k)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(line))
                .when_some(c.folder.and_then(|f| me.folders.name(f)), |d, name| d.child(div().flex_shrink_0().max_w(px(80. * k)).text_size(px(10. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(name.to_string())))
                // (the folder button walks the folders: in none, the first, the next... and out again)
                .when(can_pin && !me.folders.list.is_empty(), |d| d.child(row_button(("islet-clip-folder", i), if c.folder.is_some() { L::Folder } else { L::FolderPlus }, if c.folder.is_some() { look.effect } else { look.dim }, look, k, cx, move |me, cx| me.clip_next_folder(id, cx))))
                .when(can_pin, |d| d.child(row_button(("islet-clip-pin", i), if c.pinned { L::PinOff } else { L::Pin }, if c.pinned { look.effect } else { look.dim }, look, k, cx, move |me, cx| me.pin_clip(id, cx))))
                .child(row_button(("islet-clip-x", i), L::X, look.dim, look, k, cx, move |me, cx| me.remove_clip(id, cx)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, _, cx| {
                        cx.stop_propagation();
                        me.copy_clip(id, cx);
                    }),
                ),
        );
    }
    v_flex().w(px(size.w)).h(px(size.h)).px(px(pad)).pt(px(6. * k)).child(head).children(folders).child(list)
}

/// The notes: the list (a click opens one, "New note"), or the note being written.
fn notes_tab(me: &Island, size: Size, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let pad = 20. * k;
    let iw = size.w - 2. * pad;
    if let Some((_, state)) = &me.editing {
        let head = h_flex()
            .w(px(iw))
            .h(px(28. * k))
            .items_center()
            .gap(px(6. * k))
            .child(row_button(("islet-note-back", 0), L::ArrowLeft, look.text, look, k, cx, |me, cx| me.close_note(cx)))
            .child(div().flex_1().text_size(px(11. * k)).text_color(look.dim).child(t!("Saved when you go back")))
            // (on in a window of its own: the island can go back to its pill)
            .child(row_button(("islet-note-pop", 0), L::SquareArrowOutUpRight, look.text, look, k, cx, |me, cx| me.open_note_window(None, cx)))
            .child(row_button(("islet-note-del", 0), L::Trash, look.dim, look, k, cx, |me, cx| me.delete_note(cx)));
        let editor = div()
            .w(px(iw))
            .h(px(size.h - 28. * k - 22. * k))
            .rounded(px(12. * k))
            .bg(look.hover)
            .p(px(8. * k))
            .text_size(px(13. * k))
            .child(gpui_kit::component::input::Textarea::new(state).h_full().appearance(false));
        return v_flex().w(px(size.w)).h(px(size.h)).px(px(pad)).pt(px(6. * k)).gap(px(6. * k)).child(head).child(editor);
    }
    let notes: Vec<&super::notes::Note> = me.notebook.in_folder(me.folder_filter).collect();
    let folders = folder_row(me, iw, look, cx);
    let folders_h = if folders.is_some() { 28. * k } else { 0. };
    let head = h_flex()
        .w(px(iw))
        .h(px(26. * k))
        .items_center()
        .justify_between()
        .text_size(px(11. * k))
        .text_color(look.dim)
        .child(format!("{} · {}", t!("Notes"), notes.len()))
        .child(
            h_flex()
                .gap(px(4. * k))
                .child(row_button(("islet-note-new-window", 0), L::SquareArrowOutUpRight, look.text, look, k, cx, |me, cx| me.open_note_window(None, cx)))
                .child(
            h_flex()
                .id("islet-note-new")
                .h(px(24. * k))
                .px(px(10. * k))
                .gap(px(4. * k))
                .items_center()
                .rounded_full()
                .bg(look.hover)
                .text_color(look.text)
                .cursor_pointer()
                .hover(|s| s.bg(look.track))
                .child(Icon::new(L::Plus).size(px(12. * k)))
                .child(t!("New note"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|me, _, window, cx| {
                        cx.stop_propagation();
                        me.open_note(None, window, cx);
                    }),
                ),
                ),
        );
    let mut list = v_flex().id("islet-notes").w(px(iw)).h(px(size.h - 26. * k - 16. * k - folders_h)).overflow_y_scroll().gap(px(3. * k));
    if notes.is_empty() {
        list = list.child(div().pt(px(40. * k)).w_full().flex().justify_center().text_size(px(12. * k)).text_color(look.dim).child(t!("No notes yet.")));
    }
    for (i, n) in notes.iter().enumerate() {
        let id = n.id;
        let when = chrono::DateTime::from_timestamp_millis(n.changed_ms).map(|d| d.with_timezone(&chrono::Local).format("%d/%m %H:%M").to_string()).unwrap_or_default();
        list = list.child(
            v_flex()
                .id(("islet-note", i))
                .w(px(iw))
                .flex_shrink_0()
                .px(px(10. * k))
                .py(px(6. * k))
                .rounded(px(10. * k))
                .cursor_pointer()
                .hover(|s| s.bg(look.hover))
                .child(
                    h_flex()
                        .justify_between()
                        .gap(px(8. * k))
                        .child(div().min_w_0().text_size(px(13. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(n.title(60).unwrap_or_default()))
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .gap(px(4. * k))
                                .items_center()
                                .when(n.remind.is_some(), |d| d.child(Icon::new(L::Bell).size(px(11. * k)).text_color(look.effect)))
                                .when(!n.images.is_empty(), |d| d.child(Icon::new(L::Image).size(px(11. * k)).text_color(look.dim)))
                                .when_some(n.folder.and_then(|f| me.folders.name(f)), |d, name| d.child(div().max_w(px(70. * k)).text_size(px(10. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(name.to_string())))
                                .child(div().text_size(px(10. * k)).text_color(look.dim).child(when))
                                .child(row_button(("islet-note-row-pop", i), L::SquareArrowOutUpRight, look.dim, look, k, cx, move |me, cx| me.open_note_window(Some(id), cx))),
                        ),
                )
                .child(div().text_size(px(11. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(n.rest(80)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, window, cx| {
                        cx.stop_propagation();
                        me.open_note(Some(id), window, cx);
                    }),
                ),
        );
    }
    v_flex().w(px(size.w)).h(px(size.h)).px(px(pad)).pt(px(6. * k)).child(head).children(folders).child(list)
}

/// Quick paste: the pinned texts and the latest ones; a click pastes it where the press was.
fn paste_card(me: &Island, size: Size, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let pad = 16. * k;
    let iw = size.w - 2. * pad;
    let quick = me.clips.quick();
    let head = h_flex()
        .w(px(iw))
        .h(px(30. * k))
        .gap(px(8. * k))
        .items_center()
        .text_size(px(13. * k))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(Icon::new(L::ClipboardPaste).size(px(15. * k)).text_color(look.effect))
        .child(t!("Paste"));
    let mut list = v_flex().id("islet-paste").w(px(iw)).h(px(size.h - 30. * k - 24. * k)).overflow_y_scroll().gap(px(2. * k));
    if quick.is_empty() {
        list = list.child(div().pt(px(40. * k)).w_full().flex().justify_center().text_size(px(12. * k)).text_color(look.dim).child(t!("Copy a text first: it shows here.")));
    }
    for (i, c) in quick.iter().enumerate() {
        let id = c.id;
        list = list.child(
            h_flex()
                .id(("islet-paste-row", i))
                .w(px(iw))
                .h(px(30. * k))
                .flex_shrink_0()
                .px(px(10. * k))
                .gap(px(8. * k))
                .items_center()
                .rounded(px(10. * k))
                .cursor_pointer()
                .hover(|s| s.bg(look.hover))
                .when(c.pinned, |d| d.child(Icon::new(L::Pin).size(px(12. * k)).text_color(look.effect)))
                .child(div().flex_1().min_w_0().text_size(px(12. * k)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(clips::one_line(c.content.text().unwrap_or(""), 90)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, _, _, cx| {
                        cx.stop_propagation();
                        me.paste_clip(id, cx);
                    }),
                ),
        );
    }
    v_flex().w(px(size.w)).h(px(size.h)).px(px(pad)).py(px(12. * k)).child(head).child(list)
}

/// One line of a notice-sized card: a round icon, a title and a detail, then whatever goes on the right.
fn notice_row(k: f32, size: Size, icon: L, color: Hsla, title: String, detail: String, look: Look, right: Option<AnyElement>) -> Div {
    h_flex()
        .w(px(size.w))
        .h(px(size.h))
        .px(px(16. * k))
        .gap(px(12. * k))
        .items_center()
        .child(div().flex_shrink_0().size(px(36. * k)).rounded_full().bg(alpha(color, 0.18)).flex().items_center().justify_center().child(Icon::new(icon).size(px(19. * k)).text_color(color)))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(14. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(title))
                .child(div().text_size(px(12. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(detail)),
        )
        .children(right)
}

/// A thin progress bar.
fn thin_bar(w: f32, fraction: f32, k: f32, look: Look) -> Div {
    div().w(px(w)).h(px(4. * k)).rounded_full().bg(look.track).child(div().h_full().w(px(w * fraction.clamp(0.0, 1.0))).rounded_full().bg(look.effect))
}

/// A card that is a notice with a progress bar under its text.
fn progress_row(k: f32, size: Size, icon: L, color: Hsla, title: String, fraction: f32, look: Look, right: Option<AnyElement>) -> Div {
    let bar_w = size.w - 2. * 16. * k - 36. * k - 12. * k - if right.is_some() { 40. * k } else { 0. };
    h_flex()
        .w(px(size.w))
        .h(px(size.h))
        .px(px(16. * k))
        .gap(px(12. * k))
        .items_center()
        .child(div().flex_shrink_0().size(px(36. * k)).rounded_full().bg(alpha(color, 0.18)).flex().items_center().justify_center().child(Icon::new(icon).size(px(19. * k)).text_color(color)))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(6. * k))
                .child(
                    h_flex()
                        .w(px(bar_w))
                        .justify_between()
                        .text_size(px(13. * k))
                        .child(div().min_w_0().font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(title))
                        .child(div().flex_shrink_0().text_color(look.dim).child(format!("{}%", (fraction * 100.0).round() as u32))),
                )
                .child(thin_bar(bar_w, fraction, k, look)),
        )
        .children(right)
}

/// Files over the island: a drop target while dragged, then the devices to send them to, then the send.
fn share_card(me: &Island, size: Size, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let green: Hsla = gpui_kit::rgb(0x30D158).into();
    let red: Hsla = gpui_kit::rgb(0xFF453A).into();
    let Some(o) = &me.outgoing else { return div() };
    let close = |cx: &mut Context<Island>| Some(button("islet-share-x", L::X, 28. * k, true, look, cx, |me, cx| me.cancel_share(cx)).into_any_element());
    if o.only_folders {
        return notice_row(k, size, L::FolderOpen, look.dim, t!("Nothing to send").to_string(), t!("Drop files or folders").to_string(), look, None);
    }
    if !o.has_any() {
        return notice_row(k, size, L::Send, look.effect, t!("Drop to send").to_string(), t!("To a phone or PC with Islet on this Wi-Fi").to_string(), look, None);
    }
    if let Some(to) = &o.to {
        return match o.result {
            None => progress_row(k, size, L::Send, look.effect, format!("{} {to}", t!("Sending to")), o.fraction(), look, close(cx)),
            Some(rf_isletlan::SendResult::Delivered) => notice_row(k, size, L::CircleCheck, green, format!("{} {to}", t!("Sent to")), share::size_text(o.total), look, None),
            Some(rf_isletlan::SendResult::Declined) => notice_row(k, size, L::CircleX, look.dim, format!("{to}: {}", t!("declined")), String::new(), look, None),
            Some(rf_isletlan::SendResult::Failed) => notice_row(k, size, L::TriangleAlert, red, format!("{} {to}", t!("Couldn't send to")), t!("The other device may have closed Islet or left the network").to_string(), look, None),
        };
    }
    // the devices to send to (the island's margin all round, rows 36 high with 10 between: room to breathe)
    let pad = shape::HOME_PAD * k;
    let iw = size.w - 2. * pad;
    let row_h = 36. * k;
    let names: Vec<&str> = o.files.iter().chain(o.folders.iter()).filter_map(|p| p.file_name().and_then(|n| n.to_str())).collect();
    let what = match (o.files.len(), o.folders.len()) {
        (f, 0) => format!("{f} · {}", share::size_text(o.total)),
        (0, d) => format!("{d} {}", t!("folder(s), sent as zip")),
        (f, d) => format!("{f} · {} + {d} {}", share::size_text(o.total), t!("folder(s), sent as zip")),
    };
    let head = h_flex()
        .w(px(iw))
        .h(px(36. * k))
        .items_center()
        .gap(px(10. * k))
        .child(Icon::new(L::File).size(px(18. * k)).text_color(look.dim))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(13. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(share::names_line(&names, 2)))
                .child(div().text_size(px(11. * k)).text_color(look.dim).child(what)),
        )
        .children(close(cx));
    let mut list = v_flex().w(px(iw)).gap(px(10. * k)).mt(px(14. * k));
    // the tools that take these files (Islet's drop on the island: send them, or work on them)
    let fits = if o.folders.is_empty() { rf_tools::Tool::for_files(&o.files) } else { Vec::new() };
    if !fits.is_empty() {
        let mut row = h_flex().w(px(iw)).gap(px(8. * k)).items_center().child(Icon::new(L::Briefcase).size(px(14. * k)).text_color(look.dim));
        for (i, tool) in fits.iter().copied().filter(|t| *t != rf_tools::Tool::ViewPdf).take(3).enumerate() {
            let files = o.files.clone();
            row = row.child(chip(("islet-drop-tool", i), super::tools_window::name(tool).to_string(), look, k, cx, move |me, cx| me.open_tools(Some(tool), files.clone(), cx)));
        }
        list = list.child(row);
    }
    let room = if fits.is_empty() { 3 } else { 2 };
    // every tool, with these files (the three above are only those that fit them best)
    let all = o.files.clone();
    list = list.child(
        h_flex()
            .id("islet-drop-tools")
            .w(px(iw))
            .h(px(row_h))
            .px(px(12. * k))
            .gap(px(10. * k))
            .items_center()
            .rounded(px(12. * k))
            .bg(look.hover)
            .cursor_pointer()
            .hover(|s| s.bg(look.track))
            .text_size(px(13. * k))
            .child(Icon::new(L::Briefcase).size(px(16. * k)))
            .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(t!("Open the office tools")))
            .child(Icon::new(L::ChevronRight).size(px(14. * k)).text_color(look.dim))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, _, _, cx| {
                    cx.stop_propagation();
                    me.open_tools(None, all.clone(), cx);
                    cx.notify();
                }),
            ),
    );
    // a phone without Islet: a QR code its camera opens
    list = list.child(
        h_flex()
            .id("islet-peer-qr")
            .w(px(iw))
            .h(px(row_h))
            .px(px(12. * k))
            .gap(px(10. * k))
            .items_center()
            .rounded(px(12. * k))
            .bg(look.hover)
            .cursor_pointer()
            .hover(|s| s.bg(look.track))
            .text_size(px(13. * k))
            .child(Icon::new(L::QrCode).size(px(16. * k)))
            .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(t!("A phone, with a QR code")))
            .child(Icon::new(L::ChevronRight).size(px(14. * k)).text_color(look.dim))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|me, _, _, cx| {
                    cx.stop_propagation();
                    me.phone_send(cx);
                    cx.notify();
                }),
            ),
    );
    let devices = me.devices();
    if devices.is_empty() {
        list = list.child(
            h_flex()
                .h(px(84. * k))
                .gap(px(10. * k))
                .items_center()
                .justify_center()
                .text_size(px(12. * k))
                .text_color(look.dim)
                .child(Icon::new(L::Wifi).size(px(18. * k)))
                .child(v_flex().child(t!("Looking for devices...")).child(t!("Open Islet on the phone or PC, on the same Wi-Fi."))),
        );
    } else {
        list = list.child(div().mt(px(2. * k)).mb(px(-4. * k)).text_size(px(11. * k)).text_color(look.dim).child(t!("Send to")));
        for (i, p) in devices.iter().take(room).enumerate() {
            let peer = p.clone();
            list = list.child(
                h_flex()
                    .id(("islet-peer", i))
                    .w(px(iw))
                    .h(px(row_h))
                    .px(px(12. * k))
                    .gap(px(10. * k))
                    .items_center()
                    .rounded(px(12. * k))
                    .bg(look.hover)
                    .cursor_pointer()
                    .hover(|s| s.bg(look.track))
                    .text_size(px(13. * k))
                    .child(Icon::new(if p.phone { L::Smartphone } else if p.trusted { L::ShieldCheck } else { L::Monitor }).size(px(16. * k)))
                    .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(p.name.clone()))
                    // (a computer not paired yet: pairing makes what it sends come without a question)
                    .when_some(match (&p.via, p.trusted) { (rf_send::Via::Rustyfiles(id), false) => Some(id.clone()), _ => None }, |d, id| {
                        d.child(
                            div()
                                .id(("islet-pair", i))
                                .px(px(8. * k))
                                .py(px(2. * k))
                                .rounded(px(8. * k))
                                .text_size(px(11. * k))
                                .text_color(look.dim)
                                .hover(|s| s.bg(look.track))
                                .child(t!("Pair").to_string())
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |me, _, _, cx| {
                                        cx.stop_propagation();
                                        me.pair_device(id.clone(), cx);
                                    }),
                                ),
                        )
                    })
                    .child(Icon::new(L::Send).size(px(14. * k)).text_color(look.dim))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |me, _, _, cx| {
                            cx.stop_propagation();
                            me.send_to_device(peer.clone(), cx);
                            cx.notify();
                        }),
                    ),
            );
        }
    }
    v_flex().w(px(size.w)).h(px(size.h)).p(px(pad)).child(head).child(list)
}

/// An offer from another device: who sends what with Accept / Decline; then its progress and its end.
fn offer_card(me: &Island, size: Size, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let green: Hsla = gpui_kit::rgb(0x30D158).into();
    let red: Hsla = gpui_kit::rgb(0xFF453A).into();
    let Some(i) = me.incoming.first() else { return div() };
    let o = &i.offer;
    let more = if me.incoming.len() > 1 { format!("  (+{})", me.incoming.len() - 1) } else { String::new() };
    match &i.state {
        InState::Asking => {
            let pad = 18. * k;
            let iw = size.w - 2. * pad;
            let (title, detail, icon) = match &o.text {
                Some(text) => (format!("{} {}{more}", o.from, t!("sent a text")), share::text_preview(text, 60), L::Copy),
                None => {
                    let names: Vec<&str> = o.files.iter().map(|f| f.name.as_str()).collect();
                    (format!("{} {}{more}", o.from, t!("wants to send you files")), format!("{} · {}", share::names_line(&names, 2), share::size_text(o.total)), L::Download)
                }
            };
            let accept = if o.text.is_some() { t!("Copy") } else { t!("Accept") };
            v_flex()
                .w(px(size.w))
                .h(px(size.h))
                .px(px(pad))
                .py(px(16. * k))
                .justify_between()
                .child(
                    h_flex()
                        .w(px(iw))
                        .gap(px(12. * k))
                        .items_center()
                        .child(div().flex_shrink_0().size(px(40. * k)).rounded_full().bg(alpha(look.effect, 0.18)).flex().items_center().justify_center().child(Icon::new(icon).size(px(20. * k)).text_color(look.effect)))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_size(px(14. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(title))
                                .child(div().text_size(px(12. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(detail)),
                        ),
                )
                .child(
                    h_flex()
                        .w(px(iw))
                        .gap(px(8. * k))
                        .justify_end()
                        .child(text_button("islet-offer-no", t!("Decline").to_string(), false, look, k, cx, |me, cx| me.answer_offer(false, cx)))
                        .child(text_button("islet-offer-yes", accept.to_string(), true, look, k, cx, |me, cx| me.answer_offer(true, cx))),
                )
        }
        InState::Receiving { .. } => progress_row(k, size, L::Download, look.effect, format!("{} {}", t!("Receiving from"), o.from), i.fraction(), look, None),
        InState::Done(paths) if o.text.is_some() || paths.is_empty() => notice_row(k, size, L::CircleCheck, green, t!("Copied").to_string(), format!("{} {}", t!("Text from"), o.from), look, None),
        InState::Done(paths) => received_row(me, size, paths, o.from.clone(), look, cx),
        InState::Failed => notice_row(k, size, L::TriangleAlert, red, t!("The transfer broke off").to_string(), o.from.clone(), look, None),
        InState::Expired => notice_row(k, size, L::Clock, look.dim, t!("Not answered in time").to_string(), o.from.clone(), look, None),
    }
}

/// Files that came: the first one small when it is a picture, how many and from whom; Open (the first) and Show (in rustyfiles).
fn received_row(me: &Island, size: Size, paths: &[std::path::PathBuf], from: String, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let green: Hsla = gpui_kit::rgb(0x30D158).into();
    let first = paths.first().cloned();
    let face = match first.as_ref().filter(|p| share::is_picture(p)) {
        Some(p) => img(p.clone()).size(px(40. * k)).rounded(px(8. * k)).object_fit(ObjectFit::Cover).into_any_element(),
        None => div().size(px(36. * k)).rounded_full().bg(alpha(green, 0.18)).flex().items_center().justify_center().child(Icon::new(L::CircleCheck).size(px(20. * k)).text_color(green)).into_any_element(),
    };
    let title = match (paths.len(), first.as_ref().and_then(|p| p.file_name())) {
        (1, Some(n)) => n.to_string_lossy().to_string(),
        (n, _) => format!("{n} {}", t!("received in Downloads")),
    };
    let open = first.clone();
    h_flex()
        .w(px(size.w))
        .h(px(size.h))
        .px(px(16. * k))
        .gap(px(12. * k))
        .items_center()
        .child(face)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(14. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(title))
                .child(div().text_size(px(12. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(from)),
        )
        .when_some(open, |d, p| d.child(text_button("islet-offer-open", t!("Open").to_string(), false, look, k, cx, move |me, cx| me.open_file(p.clone(), cx))))
        .child(text_button("islet-offer-show", t!("Show").to_string(), true, look, k, cx, |me, cx| me.show_received(cx)))
}

/// A phone without Islet: the QR code its camera opens (the page that takes files and texts, or gives the files dropped), what to do,
/// and what the phone did.
fn phone_card(me: &Island, size: Size, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let Some(c) = &me.phone else { return div() };
    let side = size.h - 36. * k;
    let (n, bits) = (c.qr.0, c.qr.1.clone());
    // (white with a quiet margin of two modules, as phones read best)
    let code = gpui::canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
            let quiet = 2.;
            let m = f32::from(bounds.size.width) / (n as f32 + 2. * quiet);
            window.paint_quad(gpui::fill(bounds, gpui::white()));
            for y in 0..n {
                for x in 0..n {
                    if bits[y * n + x] {
                        let o = point(bounds.origin.x + px((x as f32 + quiet) * m), bounds.origin.y + px((y as f32 + quiet) * m));
                        window.paint_quad(gpui::fill(Bounds::new(o, gpui::size(px(m + 0.5), px(m + 0.5))), gpui::black()));
                    }
                }
            }
        },
    )
    .size(px(side))
    .rounded(px(12. * k));
    let (title, what) = if c.send {
        (t!("Send to a phone").to_string(), t!("Scan with the phone's camera, on the same Wi-Fi, and tap a file to download it.").to_string())
    } else {
        (t!("Receive from a phone").to_string(), t!("Scan with the phone's camera, on the same Wi-Fi: send photos, videos, files or a text.").to_string())
    };
    let mut status = Vec::new();
    if !c.got.is_empty() {
        status.push(format!("{} {}", c.got.len(), t!("received in Downloads")));
    }
    if c.texts > 0 {
        status.push(format!("{} {}", c.texts, t!("text(s) copied")));
    }
    if c.took > 0 {
        status.push(format!("{} {}", c.took, t!("downloaded")));
    }
    let right = v_flex()
        .flex_1()
        .min_w_0()
        .h(px(side))
        .gap(px(6. * k))
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(15. * k)).font_weight(gpui::FontWeight::SEMIBOLD).child(title))
                .child(button("islet-phone-x", L::X, 26. * k, true, look, cx, |me, cx| me.close_phone(cx))),
        )
        .child(div().text_size(px(12. * k)).text_color(look.dim).child(what))
        .child(div().text_size(px(10. * k)).text_color(look.dim).overflow_hidden().text_ellipsis().whitespace_nowrap().child(c.url.clone()))
        .child(div().flex_1())
        .when(!status.is_empty(), |d| d.child(div().text_size(px(12. * k)).text_color(look.effect).child(status.join(" · "))))
        .when(!c.got.is_empty(), |d| {
            d.child(h_flex().gap(px(6. * k)).child(text_button("islet-phone-show", t!("Show").to_string(), true, look, k, cx, |me, cx| me.show_phone_files(cx))))
        });
    h_flex().w(px(size.w)).h(px(size.h)).p(px(18. * k)).gap(px(16. * k)).items_center().child(code).child(right)
}

/// A rounded text button; the main one is filled with the accent.
fn text_button(id: &'static str, text: String, main: bool, look: Look, k: f32, cx: &mut Context<Island>, on: impl Fn(&mut Island, &mut Context<Island>) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(14. * k))
        .h(px(30. * k))
        .rounded_full()
        .flex()
        .items_center()
        .flex_shrink_0()
        .text_size(px(13. * k))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .when(main, |d| d.bg(look.effect).text_color(gpui::white()))
        .when(!main, |d| d.bg(look.hover))
        .cursor_pointer()
        .hover(move |s| if main { s.opacity(0.85) } else { s.bg(look.track) })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _, _, cx| {
                cx.stop_propagation();
                on(me, cx);
                cx.notify();
            }),
        )
        .child(text)
}

/// A small rounded text button (the timer's quick lengths).
fn chip(id: (&'static str, usize), text: String, look: Look, k: f32, cx: &mut Context<Island>, on: impl Fn(&mut Island, &mut Context<Island>) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(8. * k))
        .h(px(24. * k))
        .rounded_full()
        .bg(look.hover)
        .flex()
        .items_center()
        .text_size(px(12. * k))
        .cursor_pointer()
        .hover(|s| s.bg(look.track))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _, _, cx| {
                cx.stop_propagation();
                on(me, cx);
                cx.notify();
            }),
        )
        .child(text)
}

// Reserve some room for the artist when a long title scrolls. A short title leaves
// the entire remaining row to the artist, including the space before the equalizer.
fn music_text_rooms(row: f32, title: f32, artist: f32, gap: f32) -> (f32, f32) {
    if artist <= 0. {
        return (row, 0.);
    }
    let available = (row - gap).max(0.);
    let reserve = (artist + 1.).min(row * 0.25).min(available);
    let title_room = (title + 1.).min(available - reserve);
    (title_room, available - title_room)
}

#[cfg(test)]
mod music_layout_tests {
    use super::music_text_rooms;

    #[test]
    fn short_titles_leave_the_remaining_row_to_the_artist() {
        for k in [0.8, 1., 1.15] {
            let (title, artist) = music_text_rooms(214. * k, 52. * k, 110. * k, 6. * k);
            assert!(title >= 52. * k && artist >= 110. * k);
            assert!((title + artist + 6. * k - 214. * k).abs() < 0.001);
        }
    }

    #[test]
    fn a_long_title_scrolls_without_crowding_out_the_artist() {
        assert_eq!(music_text_rooms(200., 300., 90., 6.), (144., 50.));
        assert_eq!(music_text_rooms(200., 300., 20., 6.), (173., 21.));
        assert_eq!(music_text_rooms(200., 300., 0., 6.), (200., 0.));
    }
}

fn music_pill(me: &Island, size: Size, look: Look, now: u64, window: &mut Window) -> Div {
    let k = me.k;
    let (title, artist, playing) = me.snap.session.as_ref().map_or(("", "", false), |m| (m.title.as_str(), m.artist.trim(), m.playing));
    let art = 22. * k;
    // (in from the round ends: the cover and the bars keep clear of the edge)
    let pad = 12. * k;
    let gap = 9. * k;
    let fs = 12. * k;
    let bars_w = 4. * 3. * k + 3. * 2. * k;
    let text_w = (size.w - 2. * pad - art - bars_w - 2. * gap - 4. * k).max(10.);
    let since = now.saturating_sub(me.track_since);
    let title_w = text_width(window, title, fs, true);
    let artist_w = if artist.is_empty() { 0. } else { text_width(window, artist, fs, false) };
    let between = 6. * k;
    let (room_title, room_artist) = music_text_rooms(text_w, title_w, artist_w, between);
    let text = h_flex()
        .w(px(text_w))
        .gap(px(between))
        .items_center()
        .overflow_hidden()
        .child(measured_marquee(window, title, title_w, room_title, fs, true, look.text, since))
        .when(room_artist > 0., |d| {
            d.child(div().w(px(room_artist)).flex_shrink_0().text_size(px(fs)).line_height(px(fs * MARQUEE_LINE)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(artist.to_string()))
        });
    h_flex()
        .size_full()
        .px(px(pad))
        .gap(px(gap))
        .items_center()
        .child(art_box(me, art, 6. * k, look, now, false))
        .child(text)
        .child(bars(k, look.effect, playing, me.beat, now).ml(px(4. * k)))
}

fn rec_red() -> Hsla {
    gpui_kit::rgb(0xFF3B30).into()
}

/// The red dot's breathing while it records (still while paused).
fn rec_pulse(me: &Island, now: u64) -> f32 {
    if me.rec.as_ref().is_some_and(|r| r.paused()) { 0.45 } else { 0.55 + 0.45 * ((now as f32 / 520.0).sin() * 0.5 + 0.5) }
}

fn rec_time(me: &Island) -> String {
    let s = me.rec.as_ref().map_or(0, |r| r.elapsed().as_secs());
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// The pill while it records: the red dot and the time (the countdown's 3, 2, 1 before it).
fn rec_pill(me: &Island, look: Look, now: u64) -> Div {
    let k = me.k;
    let row = h_flex().size_full().items_center().justify_center().gap(px(10. * k)).text_size(px(14. * k)).whitespace_nowrap();
    if let Some(n) = me.countdown_left(now) {
        return row
            .child(div().size(px(10. * k)).rounded_full().bg(rec_red()))
            .child(div().font_weight(gpui::FontWeight::BOLD).text_color(rec_red()).child(format!("{n}")))
            .child(div().text_size(px(12. * k)).text_color(look.dim).child(t!("Recording in").to_string()));
    }
    let paused = me.rec.as_ref().is_some_and(|r| r.paused());
    row.child(div().size(px(10. * k)).rounded_full().bg(rec_red()).opacity(rec_pulse(me, now)))
        .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(rec_time(me)))
        .when(paused, |d| d.child(Icon::new(L::Pause).size(px(13. * k)).text_color(look.dim)))
}

/// A round button of the recording's card.
fn round(id: &'static str, icon: L, fill: Hsla, fg: Hsla, d: f32, cx: &mut Context<Island>, on: impl Fn(&mut Island, &mut Context<Island>) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .size(px(d))
        .rounded_full()
        .bg(fill)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .child(Icon::new(icon).size(px(d * 0.45)).text_color(fg))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _, _, cx| {
                cx.stop_propagation();
                on(me, cx);
                cx.notify();
            }),
        )
}

/// The recording's card: the time, then pause / resume, the microphone, stop.
fn recording_card(me: &Island, size: Size, look: Look, now: u64, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let Some(r) = &me.rec else { return div() };
    let paused = r.paused();
    let b = 44. * k;
    let mut row = h_flex()
        .w(px(size.w))
        .h(px(size.h))
        .px(px(22. * k))
        .gap(px(12. * k))
        .items_center()
        .child(div().size(px(12. * k)).rounded_full().bg(rec_red()).opacity(rec_pulse(me, now)))
        .child(
            v_flex()
                .child(div().text_size(px(24. * k)).font_weight(gpui::FontWeight::SEMIBOLD).child(rec_time(me)))
                .child(div().text_size(px(12. * k)).text_color(look.dim).child(if paused { t!("Paused") } else { t!("Recording") }.to_string())),
        )
        .child(div().flex_1())
        .child(round("islet-rec-pause", if paused { L::Play } else { L::Pause }, look.hover, look.text, b, cx, |me, cx| me.record_pause(cx)));
    if r.has_mic() {
        let muted = r.mic_muted();
        row = row.child(round("islet-rec-mic", if muted { L::MicOff } else { L::Mic }, look.hover, if muted { rec_red() } else { look.text }, b, cx, |me, cx| me.record_mute(cx)));
    }
    row.child(round("islet-rec-stop", L::Square, rec_red(), gpui::white(), b, cx, |me, cx| me.record_stop(cx)))
}

/// Islet's small clock card: the running timer's or stopwatch's time large, pause / go on, X.
fn clock_mini(me: &Island, size: Size, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let b = 44. * k;
    let watch = me.main_act() == Some(Act::Stopwatch);
    let (icon, time, running, label) = if watch {
        if me.stopwatch.running() {
            // (tenths)
            window.request_animation_frame();
        }
        // (the laps marked so far, under the time: "Stopwatch · Lap 3")
        let label = match me.laps.len() {
            0 => t!("Stopwatch").to_string(),
            n => format!("{} · {} {n}", t!("Stopwatch"), t!("Lap")),
        };
        (L::Watch, clock::stopwatch_text(me.stopwatch.shown(now)), me.stopwatch.running(), label)
    } else {
        (L::Timer, clock::countdown_text(me.timer.left(now)), me.timer.running(), t!("Timer").to_string())
    };
    h_flex()
        .w(px(size.w))
        .h(px(size.h))
        .px(px(22. * k))
        .gap(px(12. * k))
        .items_center()
        .child(Icon::new(icon).size(px(22. * k)).text_color(look.effect))
        .child(
            v_flex()
                .child(div().text_size(px(28. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().child(time))
                .child(div().text_size(px(12. * k)).text_color(look.dim).child(if running { label } else { t!("Paused").to_string() })),
        )
        .child(div().flex_1())
        // the stopwatch's lap, as on the clock card (only while it runs)
        .when(watch, |d| d.child(round("islet-mini-lap", L::Flag, look.hover, look.text, b, cx, |me, cx| me.stopwatch_lap(cx)).when(!running, |e| e.opacity(0.4))))
        .child(round("islet-mini-toggle", if running { L::Pause } else { L::Play }, look.effect, gpui::white(), b, cx, |me, cx| me.clock_mini_toggle(cx)))
        .child(round("islet-mini-close", L::X, look.hover, look.text, b, cx, |me, cx| me.clock_mini_close(cx)))
}

/// Before recording: what (a part, the whole screen), how many frames, the sound and the pointer; Cancel, Start.
fn record_setup(me: &Island, size: Size, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let c = me.rec_cfg;
    let pad = 20. * k;
    let pick = |id: (&'static str, usize), text: String, on: bool, cx: &mut Context<Island>, f: fn(&mut super::island::RecCfg)| {
        chip(id, text, look, k, cx, move |me, cx| me.rec_set(f, cx)).when(on, |d| d.bg(alpha(look.effect, 0.25)).text_color(look.effect))
    };
    let label = |s: String| div().w(px(96. * k)).flex_shrink_0().text_size(px(12. * k)).text_color(look.dim).child(s);
    let line = || h_flex().gap(px(6. * k)).items_center();
    v_flex()
        .w(px(size.w))
        .h(px(size.h))
        // (the island's margin on every side: Cancel and Start stand as far from the bottom edge as the title from the top)
        .p(px(pad))
        .gap(px(9. * k))
        .child(
            h_flex()
                .gap(px(8. * k))
                .items_center()
                .child(Icon::new(L::Video).size(px(16. * k)).text_color(rec_red()))
                .child(div().text_size(px(15. * k)).font_weight(gpui::FontWeight::SEMIBOLD).child(t!("Record the screen").to_string())),
        )
        .child(
            line()
                .child(label(t!("What").to_string()))
                .child(pick(("islet-rec-part", 0), t!("A part").to_string(), !c.screen, cx, |c| c.screen = false))
                .child(pick(("islet-rec-whole", 0), t!("Whole screen").to_string(), c.screen, cx, |c| c.screen = true)),
        )
        .child(
            line()
                .child(label(t!("Frame rate").to_string()))
                .child(pick(("islet-rec-30", 0), "30 fps".into(), c.fps == 30, cx, |c| c.fps = 30))
                .child(pick(("islet-rec-60", 0), "60 fps".into(), c.fps == 60, cx, |c| c.fps = 60)),
        )
        .child(
            line()
                .child(label(t!("Sound").to_string()))
                .child(pick(("islet-rec-sys", 0), t!("This PC's sound").to_string(), c.system, cx, |c| c.system = !c.system))
                .child(pick(("islet-rec-mic", 0), t!("Microphone").to_string(), c.mic, cx, |c| c.mic = !c.mic)),
        )
        .child(
            line()
                .child(label(t!("Pointer").to_string()))
                .child(pick(("islet-rec-cursor", 0), t!("Show").to_string(), c.cursor, cx, |c| c.cursor = !c.cursor))
                .child(pick(("islet-rec-hl", 0), t!("Highlight").to_string(), c.highlight, cx, |c| c.highlight = !c.highlight)),
        )
        .child(div().flex_1())
        .child(
            h_flex()
                .gap(px(8. * k))
                .items_center()
                .child(div().flex_1())
                .child(text_button("islet-rec-cancel", t!("Cancel").to_string(), false, look, k, cx, |me, cx| me.go_rest(cx)))
                .child(text_button("islet-rec-start", t!("Start").to_string(), true, look, k, cx, |me, cx| me.record_go(cx)).bg(rec_red())),
        )
}

/// A screenshot's card: the picture, then mark it up, send it, show it.
fn shot_card(me: &Island, size: Size, shot: crate::screenshot::Shot, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let vi = crate::i18n::use_vi();
    let status = match (shot.copied, shot.path.is_some(), shot.save_failed) {
        (true, true, _) => t!("Copied and saved"),
        (true, false, false) => t!("Copied"),
        (true, false, true) => if vi { "Đã sao chép, lưu lỗi" } else { "Copied, save failed" },
        (false, true, _) => if vi { "Đã lưu, sao chép lỗi" } else { "Saved, copy failed" },
        _ => t!("Could not copy"),
    };
    let (edit, ocr, send, save) = (shot.clone(), shot.clone(), shot.clone(), shot.clone());
    let header = h_flex().w_full().h(px(44. * k)).gap(px(12. * k)).items_center()
        .child(img(shot.image).w(px(56. * k)).h(px(44. * k)).rounded(px(8. * k)).object_fit(ObjectFit::Cover))
        .child(v_flex().flex_1().min_w_0().overflow_hidden()
            .child(div().w_full().text_size(px(14. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().text_ellipsis().child(t!("Screenshot taken").to_string()))
            .child(div().w_full().text_size(px(11. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(status)));
    let actions = h_flex().w_full().gap(px(8. * k)).justify_end().items_center()
        .child(text_button("islet-shot-edit", t!("Mark up").to_string(), true, look, k, cx, move |me, cx| me.review_shot(edit.clone(), me.s.screenshot_autosave, cx)))
        .child(text_button("islet-shot-text", t!("Get text").to_string(), false, look, k, cx, move |me, cx| me.shot_text(ocr.clone(), cx)))
        .child(text_button("islet-shot-send", if send.path.is_some() { t!("Send") } else if vi { "Lưu và gửi" } else { "Save & send" }.into(), false, look, k, cx, move |me, cx| {
            if let Some(path) = &send.path { me.send_file(path.clone(), cx); } else { me.save_shot(send.clone(), true, cx); }
        }))
        .child(text_button("islet-shot-show", if save.path.is_some() { t!("Show") } else { t!("Save") }.into(), false, look, k, cx, move |me, cx| {
            if let Some(path) = &save.path { me.show_file(path.clone(), cx); } else { me.save_shot(save.clone(), false, cx); }
        }));
    v_flex().w(px(size.w)).h(px(size.h)).px(px(18. * k)).gap(px(8. * k)).justify_center()
        .child(header).child(actions)
}

/// A recording's card: saved (open, send, show), or why it failed.
fn recorded_card(me: &Island, size: Size, r: Result<std::path::PathBuf, String>, look: Look, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let path = match r {
        Ok(p) => p,
        Err(e) => return notice_row(k, size, L::TriangleAlert, rec_red(), t!("The recording failed").to_string(), e, look, None),
    };
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let (p1, p2, p3) = (path.clone(), path.clone(), path);
    let green: Hsla = gpui_kit::rgb(0x30D158).into();
    h_flex()
        .w(px(size.w))
        .h(px(size.h))
        .px(px(14. * k))
        .gap(px(10. * k))
        .items_center()
        .child(div().flex_shrink_0().size(px(40. * k)).rounded_full().bg(alpha(green, 0.18)).flex().items_center().justify_center().child(Icon::new(L::Video).size(px(19. * k)).text_color(green)))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(14. * k)).font_weight(gpui::FontWeight::SEMIBOLD).whitespace_nowrap().child(t!("Video saved").to_string()))
                .child(div().text_size(px(11. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(name)),
        )
        .child(text_button("islet-vid-open", t!("Open").to_string(), true, look, k, cx, move |me, cx| me.open_and_close(p1.clone(), cx)))
        .child(text_button("islet-vid-send", t!("Send").to_string(), false, look, k, cx, move |me, cx| me.send_file(p2.clone(), cx)))
        .child(text_button("islet-vid-show", t!("Show").to_string(), false, look, k, cx, move |me, cx| me.show_file(p3.clone(), cx)))
}

/// The pill while HyperDownload downloads: the icon, the file's name (scrolling when long) over its bar, then the percent and the size
/// done of the whole ("45% · 120.0 MB / 260.0 MB"); several downloads as one ("3 files").
fn download_pill(me: &Island, size: Size, look: Look, now: u64, window: &mut Window) -> Div {
    let k = me.k;
    let Some((name, done, total, _)) = super::downloads::total(&me.downloads, &t!("files")) else { return div() };
    let paused = me.downloads.iter().all(|d| d.paused);
    let pad = 12. * k;
    let gap = 9. * k;
    let fs = 12. * k;
    let icon = 22. * k;
    let right = format!("{} · {}", super::downloads::percent_text(done, total), super::downloads::bytes_text(done, total));
    let right_w = text_width(window, &right, 11. * k, false) + 2. * k;
    let text_w = (size.w - 2. * pad - icon - right_w - 2. * gap).max(10.);
    let fraction = if total == 0 { 0.0 } else { (done as f64 / total as f64) as f32 };
    h_flex()
        .size_full()
        .px(px(pad))
        .gap(px(gap))
        .items_center()
        .child(
            div()
                .flex_shrink_0()
                .size(px(icon))
                .rounded_full()
                .bg(alpha(look.effect, 0.2))
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(if paused { L::Pause } else { L::Download }).size(px(13. * k)).text_color(look.effect)),
        )
        .child(
            v_flex()
                .w(px(text_w))
                .gap(px(3. * k))
                .child(marquee(window, &name, text_w, fs, true, look.text, now.saturating_sub(me.track_since)))
                .child(thin_bar(text_w, fraction, k * 0.75, look)),
        )
        .child(div().flex_shrink_0().w(px(right_w)).text_size(px(11. * k)).text_color(look.dim).whitespace_nowrap().child(right))
}

/// The downloads' card: each download with its bar, percent, size, speed and the time left; pause or resume, cancel.
fn downloads_card(me: &Island, size: Size, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let pad = 18. * k;
    let iw = size.w - 2. * pad;
    let b = 28. * k;
    let all = super::downloads::total(&me.downloads, &t!("files"));
    let head_right = all.as_ref().map(|(_, done, total, speed)| {
        let mut s = super::downloads::percent_text(*done, *total);
        if *speed > 0 {
            s = format!("{s} · {}/s", super::share::size_text(*speed));
        }
        s
    });
    let head = h_flex()
        .w(px(iw))
        .h(px(40. * k))
        .gap(px(8. * k))
        .items_center()
        .child(Icon::new(L::Download).size(px(16. * k)).text_color(look.effect))
        .child(div().text_size(px(14. * k)).font_weight(gpui::FontWeight::SEMIBOLD).child(t!("Downloads").to_string()))
        .child(div().flex_1())
        .children(head_right.map(|s| div().text_size(px(12. * k)).text_color(look.dim).whitespace_nowrap().child(s)));
    let mut list = v_flex().w(px(iw)).gap(px(4. * k));
    let name_w = iw - 2. * b - 16. * k;
    for (i, d) in me.downloads.iter().take(shape::DOWNLOAD_ROWS).enumerate() {
        let mut line = format!("{} · {}", super::downloads::percent_text(d.done, d.total), super::downloads::bytes_text(d.done, d.total));
        if d.paused {
            line = format!("{line} · {}", t!("Paused"));
        } else {
            if d.speed > 0 {
                line = format!("{line} · {}/s", super::share::size_text(d.speed));
            }
            if let Some(left) = super::downloads::left_text(d.done, d.total, d.speed) {
                line = format!("{line} · {left}");
            }
        }
        let (g1, g2) = (d.gid.clone(), d.gid.clone());
        let paused = d.paused;
        list = list.child(
            h_flex()
                .id(("islet-dl-row", i))
                .w(px(iw))
                .h(px(56. * k))
                .gap(px(8. * k))
                .items_center()
                .child(
                    v_flex()
                        .w(px(name_w))
                        .gap(px(4. * k))
                        .child(marquee(window, &d.name, name_w, 13. * k, true, look.text, now.saturating_sub(me.track_since)))
                        .child(thin_bar(name_w, d.fraction(), k, look))
                        .child(div().text_size(px(11. * k)).text_color(look.dim).whitespace_nowrap().overflow_hidden().text_ellipsis().child(line)),
                )
                .child(div().flex_1())
                .child(button_i(("islet-dl-pause", i), if paused { L::Play } else { L::Pause }, b, look, cx, move |me, cx| {
                    me.download_do(g1.clone(), if paused { "aria2.unpause" } else { "aria2.pause" }, cx)
                }))
                .child(button_i(("islet-dl-cancel", i), L::X, b, look, cx, move |me, cx| me.download_do(g2.clone(), "aria2.remove", cx))),
        );
    }
    if me.downloads.len() > shape::DOWNLOAD_ROWS {
        list = list.child(div().text_size(px(11. * k)).text_color(look.dim).child(format!("+{} {}", me.downloads.len() - shape::DOWNLOAD_ROWS, t!("more in Rustyfiles"))));
    }
    v_flex().w(px(size.w)).h(px(size.h)).px(px(pad)).py(px(6. * k)).child(head).child(list)
}

/// A round icon button of a list (its id with the row's number).
fn button_i(id: (&'static str, usize), icon: L, size: f32, look: Look, cx: &mut Context<Island>, on: impl Fn(&mut Island, &mut Context<Island>) + 'static) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .size(px(size))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(look.hover))
        .child(Icon::new(icon).size(px(size * 0.5)).text_color(look.text))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _, _, cx| {
                cx.stop_propagation();
                on(me, cx);
                cx.notify();
            }),
        )
}

/// A bubble beside the pill (`acts.rs`), round: in the middle the cover for the music, the timer's or the stopwatch's symbol; around
/// it a ring of light that runs as the time does (the song's progress, what is left of the timer, the stopwatch's seconds). A click
/// puts it on the pill.
#[allow(clippy::too_many_arguments)]
pub(super) fn bubble(me: &Island, act: Act, size: Size, pal: Palette, fallback: bool, now: u64, island: WeakEntity<Island>) -> Div {
    let look = look_of(me, pal);
    let k = me.k;
    let mut b = div()
        .size_full()
        .relative()
        .rounded(px(size.r))
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(look.text)
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = island.update(cx, |me, cx| me.promote(act, cx));
        });
    if fallback {
        b = b.bg(look.panel);
    }
    let stroke = 2.5 * k;
    let inset = 3. * k;
    let fraction = match act {
        Act::Music => me.position().filter(|(_, len)| *len > 0).map_or(0.0, |(p, len)| p as f32 / len as f32),
        Act::Timer if me.timer.set_ms > 0 => me.timer.left(now) as f32 / me.timer.set_ms as f32,
        Act::Timer => 0.0,
        Act::Stopwatch => (me.stopwatch.shown(now) % 60_000) as f32 / 60_000.0,
        Act::Record => me.rec.as_ref().map_or(0.0, |r| (r.elapsed().as_millis() % 60_000) as f32 / 60_000.0),
        Act::Download => super::downloads::total(&me.downloads, "").map_or(0.0, |(_, done, total, _)| if total == 0 { 0.0 } else { (done as f64 / total as f64) as f32 }),
    };
    let inner = size.h - 2. * (inset + stroke + 2. * k);
    let glyph = size.h * 0.42;
    let middle = match act {
        Act::Music => art_box(me, inner, inner / 2., look, now, false).into_any_element(),
        // Lucide's timer face sits 2/24 below the middle of its box (the knob is on top): lift it so the face is centred in the ring
        Act::Timer => Icon::new(L::Timer).size(px(glyph)).relative().top(px(-glyph * 2. / 24.)).text_color(look.effect).into_any_element(),
        Act::Stopwatch => Icon::new(L::Watch).size(px(glyph)).text_color(look.effect).into_any_element(),
        Act::Record => div().size(px(glyph * 0.6)).rounded_full().bg(rec_red()).opacity(rec_pulse(me, now)).into_any_element(),
        Act::Download => Icon::new(L::Download).size(px(glyph)).text_color(look.effect).into_any_element(),
    };
    // the ring and what it holds are centred on the same box: the whole bubble, whatever size its window ends up
    let holder = div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().child(middle);
    b.child(holder).child(ring(inset, stroke, fraction, effect_fill(me, look), alpha(look.track, 0.9)))
}

/// A ring of light around a round bubble: the track all round, the part done from the top, clockwise.
fn ring(inset: f32, stroke: f32, fraction: f32, color: Hsla, track: Hsla) -> impl IntoElement {
    let fraction = fraction.clamp(0.0, 1.0);
    gpui::canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
            let c = bounds.center();
            let d = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
            let r = d / 2. - inset - stroke / 2.;
            let arc = |to: f32| {
                let n = ((to * 96.).ceil() as usize).max(2);
                let mut p = gpui::PathBuilder::stroke(px(stroke));
                for i in 0..=n {
                    let a = -std::f32::consts::FRAC_PI_2 + to * std::f32::consts::TAU * i as f32 / n as f32;
                    let at = point(c.x + px(r * a.cos()), c.y + px(r * a.sin()));
                    if i == 0 { p.move_to(at) } else { p.line_to(at) }
                }
                p.build().ok()
            };
            if let Some(p) = arc(1.0) {
                window.paint_path(p, track);
            }
            if fraction > 0.002
                && let Some(p) = arc(fraction.min(0.9995))
            {
                window.paint_path(p, color);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[allow(clippy::too_many_arguments)]
fn player(me: &Island, size: Size, pad: f32, look: Look, now: u64, window: &mut Window, cx: &mut Context<Island>) -> Div {
    let k = me.k;
    let Some(m) = me.snap.session.as_ref() else { return div() };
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
        .child(div().absolute().left_0().top(px((14. * k - thick) / 2.)).w(px(w * frac)).h(px(thick)).rounded_full().bg(effect_fill(me, look)))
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
    let _ = (now, glow);
    div().flex_shrink_0().child(pic)
}

/// The progress bar's (and the ring's) fill: the effect colour, brighter on the music's beat (Islet's one effect kept).
fn effect_fill(me: &Island, look: Look) -> Hsla {
    if me.playing() { alpha(look.effect, 0.55 + 0.45 * me.beat) } else { look.effect }
}

/// The "now playing" bars: they bounce to the music's beat (the output's level, `beat`) while it plays, each a little differently, and
/// rest low while it is paused.
fn bars(k: f32, color: Hsla, playing: bool, beat: f32, now: u64) -> Div {
    const SPEED: [f32; 4] = [5.1, 7.3, 4.2, 6.4];
    const PHASE: [f32; 4] = [0.0, 1.3, 2.1, 0.7];
    const WEIGHT: [f32; 4] = [0.85, 1.0, 0.7, 0.92];
    let h = 14. * k;
    let mut row = h_flex().h(px(h)).items_end().gap(px(2. * k)).flex_shrink_0();
    for i in 0..4 {
        let wobble = 0.75 + 0.25 * (now as f32 / 1000.0 * SPEED[i] + PHASE[i]).sin().abs();
        let level = if playing { 0.22 + 0.78 * (beat * WEIGHT[i] * wobble).clamp(0.0, 1.0) } else { 0.25 };
        row = row.child(div().w(px(3. * k)).h(px(h * level)).rounded(px(1.5 * k)).bg(color));
    }
    row
}

/// How wide a text is drawn (logical px).
fn text_width(window: &Window, text: &str, size: f32, bold: bool) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    // (measured once a text, size and weight: the running title is drawn at every frame)
    thread_local! {
        static WIDTHS: std::cell::RefCell<std::collections::HashMap<(String, u32, bool), f32>> = Default::default();
    }
    let key = (text.to_string(), size.to_bits(), bold);
    if let Some(w) = WIDTHS.with(|m| m.borrow().get(&key).copied()) {
        return w;
    }
    let w = measure(window, text, size, bold);
    WIDTHS.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 256 {
            m.clear();
        }
        m.insert(key, w);
    });
    w
}

fn measure(window: &Window, text: &str, size: f32, bold: bool) -> f32 {
    let mut font = window.text_style().font();
    if bold {
        font.weight = gpui::FontWeight::SEMIBOLD;
    }
    let run = TextRun { len: text.len(), font, color: Hsla::default(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().layout_line(text, px(size), &[run], None).width)
}

/// A text in a box `w` wide: as it is when it fits, else running round continuously (Islet's rule for titles that do not fit). `ms`:
/// how long the text has been shown (it starts still for a moment).
/// A running text's line height, a share of its size: room above and below for accents (Vietnamese ones stack high) and emoji.
const MARQUEE_LINE: f32 = 1.5;

fn marquee(window: &Window, text: &str, w: f32, size: f32, bold: bool, color: Hsla, ms: u64) -> AnyElement {
    let tw = text_width(window, text, size, bold);
    measured_marquee(window, text, tw, w, size, bold, color, ms)
}

#[allow(clippy::too_many_arguments)]
fn measured_marquee(window: &Window, text: &str, tw: f32, w: f32, size: f32, bold: bool, color: Hsla, ms: u64) -> AnyElement {
    // One line height for the still and the running text, and the running text's clip exactly that tall. It used to be GPUI's own
    // (about 1.62 × the size) inside a clip 1.4 × the size, pinned to the clip's top: the running title sat lower than the still
    // one and its feet were cut (an emoji's most of all).
    let line = size * MARQUEE_LINE;
    let style = |d: Div| {
        let d = d.text_size(px(size)).line_height(px(line)).text_color(color).whitespace_nowrap();
        if bold { d.font_weight(gpui::FontWeight::SEMIBOLD) } else { d }
    };
    if tw <= w {
        return style(div().w(px(w)).overflow_hidden()).child(text.to_string()).into_any_element();
    }
    let gap = size * 2.5;
    let off = shape::marquee_offset(tw, gap, 32.0 * size / 14.0, ms);
    // a running text is drawn at the screen's own rate (60, 120, 144 Hz...), frame after frame, while it is on the island
    window.request_animation_frame();
    style(div().w(px(w)).h(px(line)).overflow_hidden().relative())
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
