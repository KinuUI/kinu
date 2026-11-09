use crate::ui::button::{Button, ButtonVariant};
use gpui::{Context, Window, prelude::*};

#[derive(Default)]
pub struct ButtonOutlineExample;
impl ButtonOutlineExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonOutlineExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("button")
            .variant(ButtonVariant::Outline)
            .child(gpui::text!("Outline"))
    }
}
