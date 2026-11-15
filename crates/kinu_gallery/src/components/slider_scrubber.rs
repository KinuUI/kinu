use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue, SliderVariant};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct ScrubberSliderPreview {
    value: SliderValue,
}
impl ScrubberSliderPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: SliderValue::Single(50.),
        }
    }
}
impl Render for ScrubberSliderPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(288.)).child(
            Slider::new(
                "slider-scrubber",
                self.value.clone(),
                SliderScale::new(0., 100., 1., 10.),
            )
            .variant(SliderVariant::Scrubber)
            .label("Volume")
            .format_value(|v| format!("{v}%").into())
            .on_change(cx.listener(|this, event: &SliderChange, _, cx| {
                this.value = event.value.clone();
                cx.notify();
            })),
        )
    }
}
