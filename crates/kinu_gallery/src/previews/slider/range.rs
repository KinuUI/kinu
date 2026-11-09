use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px};
use kinu_ui::{
    ColorScheme, Slider, SliderChange, SliderScale, SliderThumb, SliderTrack, SliderValue,
};

pub struct RangeSlider {
    value: SliderValue,
}
impl RangeSlider {
    pub fn new() -> Self {
        Self {
            value: SliderValue::Range(vec![25., 45.]),
        }
    }
}
impl Render for RangeSlider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let track: Hsla = Oklcha::new(if dark { 0.269 } else { 0.922 }, 0., 0., 1.).into();
        Slider::new(
            "range",
            self.value.clone(),
            SliderScale::new(0., 100., 1., 10.),
            SliderTrack::new(div().bg(foreground))
                .w_full()
                .h(px(4.))
                .bg(track),
        )
        .w(px(224.))
        .h(px(28.))
        .thumb(thumb("minimum", "Minimum value", foreground, background))
        .thumb(thumb("maximum", "Maximum value", foreground, background))
        .on_change(cx.listener(|this, change: &SliderChange, _, cx| {
            this.value = change.value.clone();
            cx.notify();
        }))
    }
}

fn thumb(id: &'static str, label: &'static str, foreground: Hsla, background: Hsla) -> SliderThumb {
    SliderThumb::new(id, label)
        .size(px(16.))
        .border_1()
        .border_color(foreground)
        .rounded_none()
        .bg(background)
        .focus_visible(move |style| {
            style
                .outline_width(px(2.))
                .outline_offset(px(2.))
                .outline_color(foreground)
        })
}
