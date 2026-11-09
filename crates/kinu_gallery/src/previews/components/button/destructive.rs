use crate::ui::button::{Button, ButtonVariant};
use gpui::{Context, Window, prelude::*};

#[derive(Default)]
pub struct ButtonDestructiveExample;
impl ButtonDestructiveExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonDestructiveExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("button")
            .variant(ButtonVariant::Destructive)
            .child(gpui::text!("Destructive"))
    }
}
