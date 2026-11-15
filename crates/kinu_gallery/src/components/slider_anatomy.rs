use crate::ui::slider::{Slider, SliderChange, SliderScale, SliderValue};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct SliderAnatomy {
    value: SliderValue,
}
impl SliderAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: SliderValue::Single(25.),
        }
    }
}
impl Render for SliderAnatomy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(288.)).child(
            Slider::new(
                "slider-anatomy",
                self.value.clone(),
                SliderScale::new(0., 100., 1., 10.),
            )
            .compact()
            .on_change(cx.listener(|this, event: &SliderChange, _, cx| {
                this.value = event.value.clone();
                cx.notify();
            })),
        )
    }
}
pub fn anatomy(cx: &mut Context<SliderAnatomy>) -> SliderAnatomy {
    SliderAnatomy::new(cx)
}
