use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct DefaultDisabledSliderPreview {
    value: SliderValue,
}
impl DefaultDisabledSliderPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: SliderValue::Single(2.),
        }
    }
}
impl Render for DefaultDisabledSliderPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(288.)).child(
            Slider::new(
                "slider-default-disabled",
                self.value.clone(),
                SliderScale::new(0., 4., 1., 1.),
            )
            .label("Roundness")
            .disabled(true)
            .on_change(cx.listener(|this, event: &SliderChange, _, cx| {
                this.value = event.value.clone();
                cx.notify();
            })),
        )
    }
}
