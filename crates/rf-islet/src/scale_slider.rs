//! Island size control shared by both settings windows.

use gpui_kit::*;
use crate::settings::{DEFAULT_SCALE, SCALES, scale_index};

const RADIUS: f32 = 8.;

fn value_at(x: f32, width: f32, clicks: usize) -> u8 {
    if clicks == 2 {
        return DEFAULT_SCALE;
    }
    let fraction = ((x - RADIUS) / (width - 2. * RADIUS).max(1.)).clamp(0., 1.);
    SCALES[(fraction * (SCALES.len() - 1) as f32).round() as usize]
}

struct ScaleDrag;

impl Render for ScaleDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub fn slider(id: &'static str, value: u8, accent: Hsla, track: Hsla, apply: fn(u8, &mut App)) -> AnyElement {
    let index = scale_index(value);
    let fraction = index as f32 / (SCALES.len() - 1) as f32;
    let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
    let probe = bounds.clone();
    let bar = div().id(id).relative().flex_shrink_0().w(px(156.)).h(px(28.)).cursor_pointer()
        .child(canvas(move |b, _, _| probe.set(b), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
        .child(div().absolute().left(px(RADIUS)).right(px(RADIUS)).top(px(12.)).h(px(4.)).rounded_full().bg(track)
            .child(div().h_full().w(relative(fraction)).rounded_full().bg(accent)))
        .child(div().absolute().left_0().right(px(2. * RADIUS)).top(px(6.)).h(px(2. * RADIUS))
            .child(div().absolute().left(relative(fraction)).size(px(2. * RADIUS)).rounded_full().bg(accent)))
        .on_click(move |ev, _, cx| {
            let b = bounds.get();
            apply(value_at((ev.position().x - b.left()).into(), b.size.width.into(), ev.click_count()), cx);
        })
        .on_drag(ScaleDrag, |_, _, _, cx| cx.new(|_| ScaleDrag))
        .on_drag_move::<ScaleDrag>(move |ev, _, cx| {
            let b = ev.bounds;
            apply(value_at((ev.event.position.x - b.left()).into(), b.size.width.into(), 1), cx);
        });
    div().flex().items_center().gap_2().child(bar)
        .child(div().w(px(42.)).text_right().text_sm().child(format!("{}%", SCALES[index])))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{RADIUS, value_at};

    #[test]
    fn slider_steps_clamp_and_double_click_resets_anywhere() {
        for (i, expected) in (80..=115).step_by(5).enumerate() {
            let x = RADIUS + 20. * i as f32;
            assert_eq!(value_at(x, 156., 1), expected);
            assert_eq!(value_at(x, 156., 2), 85);
        }
        assert_eq!(value_at(-20., 156., 1), 80);
        assert_eq!(value_at(200., 156., 1), 115);
    }
}
