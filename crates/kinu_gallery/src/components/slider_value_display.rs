use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue, ValuePosition};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;
pub struct ValueDisplaySliderPreview {
    left: SliderValue,
    right: SliderValue,
    tooltip: SliderValue,
}
impl ValueDisplaySliderPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            left: SliderValue::Single(40.),
            right: SliderValue::Single(60.),
            tooltip: SliderValue::Single(50.),
        }
    }
}
impl Render for ValueDisplaySliderPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(288.))
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(
                Slider::new(
                    "left",
                    self.left.clone(),
                    SliderScale::new(0., 100., 1., 10.),
                )
                .value_position(ValuePosition::Left)
                .label("Volume")
                .on_change(cx.listener(|this, e: &SliderChange, _, cx| {
                    this.left = e.value.clone();
                    cx.notify();
                })),
            )
            .child(
                Slider::new(
                    "right",
                    self.right.clone(),
                    SliderScale::new(0., 100., 1., 10.),
                )
                .value_position(ValuePosition::Right)
                .label("Volume")
                .on_change(cx.listener(|this, e: &SliderChange, _, cx| {
                    this.right = e.value.clone();
                    cx.notify();
                })),
            )
            .child(
                Slider::new(
                    "tooltip",
                    self.tooltip.clone(),
                    SliderScale::new(0., 100., 1., 10.),
                )
                .value_position(ValuePosition::Tooltip)
                .on_change(cx.listener(|this, e: &SliderChange, _, cx| {
                    this.tooltip = e.value.clone();
                    cx.notify();
                })),
            )
    }
}
