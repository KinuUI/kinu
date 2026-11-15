use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct RangeSliderPreview {
    value: SliderValue,
}
impl RangeSliderPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: SliderValue::Range(vec![25., 75.]),
        }
    }
}
impl Render for RangeSliderPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(288.)).child(
            Slider::new(
                "slider-range",
                self.value.clone(),
                SliderScale::new(0., 100., 1., 10.),
            )
            .on_change(cx.listener(|this, event: &SliderChange, _, cx| {
                this.value = event.value.clone();
                cx.notify();
            })),
        )
    }
}
