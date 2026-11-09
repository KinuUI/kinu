use crate::ui::button::{Button, ButtonVariant};
use gpui::{Context, Window, prelude::*};

#[derive(Default)]
pub struct ButtonSecondaryExample;
impl ButtonSecondaryExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonSecondaryExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("button")
            .variant(ButtonVariant::Secondary)
            .child(gpui::text!("Secondary"))
    }
}
