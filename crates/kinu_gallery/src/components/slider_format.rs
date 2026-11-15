use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct FormatSliderPreview {
    value: SliderValue,
}
impl FormatSliderPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: SliderValue::Single(75.),
        }
    }
}
impl Render for FormatSliderPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(288.)).child(
            Slider::new(
                "slider-format",
                self.value.clone(),
                SliderScale::new(0., 100., 1., 10.),
            )
            .compact()
            .label("Opacity")
            .format_value(|v| format!("{v}%").into())
            .on_change(cx.listener(|this, event: &SliderChange, _, cx| {
                this.value = event.value.clone();
                cx.notify();
            })),
        )
    }
}
