use crate::ui::button::{Button, ButtonVariant};
use gpui::{Context, Window, prelude::*};

#[derive(Default)]
pub struct ButtonGhostExample;
impl ButtonGhostExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonGhostExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("button")
            .variant(ButtonVariant::Ghost)
            .child(gpui::text!("Ghost"))
    }
}
