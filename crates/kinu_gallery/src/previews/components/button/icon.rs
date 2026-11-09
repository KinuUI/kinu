use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Window, prelude::*};

#[derive(Default)]
pub struct ButtonIconExample;
impl ButtonIconExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonIconExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("button")
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Icon)
            .accessibility_label("Upgrade")
            .child(Icon::new(IconName::CircleFadingArrowUp))
    }
}
