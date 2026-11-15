use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;
pub struct StepsSliderPreview {
    quarter: SliderValue,
    tenth: SliderValue,
}
impl StepsSliderPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            quarter: SliderValue::Single(50.),
            tenth: SliderValue::Single(50.),
        }
    }
}
impl Render for StepsSliderPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(288.))
            .flex()
            .flex_col()
            .child(
                Slider::new(
                    "quarter",
                    self.quarter.clone(),
                    SliderScale::new(0., 100., 25., 25.),
                )
                .show_steps(true)
                .on_change(cx.listener(|this, e: &SliderChange, _, cx| {
                    this.quarter = e.value.clone();
                    cx.notify();
                })),
            )
            .child(
                Slider::new(
                    "tenth",
                    self.tenth.clone(),
                    SliderScale::new(0., 100., 10., 10.),
                )
                .show_steps(true)
                .on_change(cx.listener(|this, e: &SliderChange, _, cx| {
                    this.tenth = e.value.clone();
                    cx.notify();
                })),
            )
    }
}
