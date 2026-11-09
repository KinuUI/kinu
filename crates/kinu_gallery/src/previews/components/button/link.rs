use crate::ui::button::{Button, ButtonVariant};
use gpui::{Context, Window, prelude::*};

#[derive(Default)]
pub struct ButtonLinkExample;
impl ButtonLinkExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonLinkExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("button")
            .variant(ButtonVariant::Link)
            .child(gpui::text!("Link"))
    }
}
