use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct NonUniformSliderPreview {
    value: SliderValue,
}
impl NonUniformSliderPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: SliderValue::Single(0.7),
        }
    }
}
impl Render for NonUniformSliderPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(288.)).child(
            Slider::new(
                "slider-non-uniform",
                self.value.clone(),
                SliderScale::discrete([0.1, 0.5, 0.7, 1.1, 1.3]),
            )
            .show_steps(true)
            .label("Rating")
            .format_value(|v| format!("{v} A").into())
            .on_change(cx.listener(|this, event: &SliderChange, _, cx| {
                this.value = event.value.clone();
                cx.notify();
            })),
        )
    }
}
