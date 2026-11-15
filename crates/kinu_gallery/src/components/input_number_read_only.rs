use crate::ui::input::NumberInput;
use gpui::{Context, IntoElement, Render, Styled, Window, px};

pub struct ReadOnlyNumberInputPreview;
impl ReadOnlyNumberInputPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for ReadOnlyNumberInputPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        NumberInput::new("seats", Some(2.))
            .min(1.)
            .read_only(true)
            .accessibility_label("Seats")
            .max_w(px(320.))
    }
}
