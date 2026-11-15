use crate::ui::input::NumberInput;
use gpui::{Context, IntoElement, Render, Styled, Window, px};
use kinu_ui::NumberFieldChange;

pub struct NumberInputPreview {
    seats: Option<f64>,
}
impl NumberInputPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { seats: None }
    }
}
impl Render for NumberInputPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        NumberInput::new("seats", self.seats)
            .min(1.)
            .placeholder("Seats")
            .accessibility_label("Seats")
            .max_w(px(320.))
            .on_change(cx.listener(|this, change: &NumberFieldChange, _, cx| {
                this.seats = change.value;
                cx.notify();
            }))
    }
}
