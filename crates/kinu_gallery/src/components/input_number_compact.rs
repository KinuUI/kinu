use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use crate::ui::input::NumberInput;
use gpui::{Context, IntoElement, Render, Styled, Window, px};
use kinu_ui::NumberFieldChange;

pub struct CompactNumberInputPreview {
    seats: Option<f64>,
}
impl CompactNumberInputPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { seats: None }
    }
}
impl Render for CompactNumberInputPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        NumberInput::new("seats", self.seats)
            .tokens(tokens.clone())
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
