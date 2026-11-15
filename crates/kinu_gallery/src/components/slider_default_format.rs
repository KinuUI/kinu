use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct DefaultFormatSliderPreview {
    value: SliderValue,
}
impl DefaultFormatSliderPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: SliderValue::Single(2.),
        }
    }
}
impl Render for DefaultFormatSliderPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(288.)).child(
            Slider::new(
                "slider-default-format",
                self.value.clone(),
                SliderScale::new(0., 4., 1., 1.),
            )
            .label("Quality")
            .format_value(|v| {
                match v as u8 {
                    0 => "Off",
                    1 => "Low",
                    2 => "Medium",
                    3 => "High",
                    _ => "Ultra",
                }
                .into()
            })
            .on_change(cx.listener(|this, event: &SliderChange, _, cx| {
                this.value = event.value.clone();
                cx.notify();
            })),
        )
    }
}
