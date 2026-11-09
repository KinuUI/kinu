use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px};
use kinu_ui::{
    ColorScheme, Field, FieldLabel, Slider, SliderChange, SliderScale, SliderThumb, SliderTrack,
    SliderValue,
};

pub struct StepsSlider {
    value: SliderValue,
}
impl StepsSlider {
    pub fn new() -> Self {
        Self {
            value: SliderValue::Single(400.),
        }
    }
}
impl Render for StepsSlider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let track: Hsla = Oklcha::new(if dark { 0.269 } else { 0.922 }, 0., 0., 1.).into();
        let field = Field::new(
            "weight-field",
            Slider::new(
                "weight",
                self.value.clone(),
                SliderScale::new(100., 900., 100., 200.),
                SliderTrack::new(div().bg(foreground))
                    .w_full()
                    .h(px(4.))
                    .bg(track),
            )
            .w(px(224.))
            .h(px(28.))
            .thumb(
                SliderThumb::new("weight-thumb", "Font weight")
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
                    }),
            )
            .on_change(cx.listener(|this, change: &SliderChange, _, cx| {
                this.value = change.value.clone();
                cx.notify();
            })),
        )
        .label(FieldLabel::new("Font weight"))
        .w(px(224.))
        .flex()
        .flex_col()
        .items_start();
        div()
            .relative()
            .w(px(224.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(foreground)
            .child(field)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .child(format!("{:.0}", self.value.values()[0])),
            )
    }
}
