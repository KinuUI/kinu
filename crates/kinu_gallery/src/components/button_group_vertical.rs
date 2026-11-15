use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::button_group::ButtonGroup;
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, ParentElement, Render, Window};

pub struct VerticalButtonGroupExample;
impl VerticalButtonGroupExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for VerticalButtonGroupExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ButtonGroup::new("media")
            .vertical()
            .accessibility_label("Media controls")
            .child(
                Button::new("increase")
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Icon)
                    .accessibility_label("Increase")
                    .icon_start(Icon::new(IconName::Plus)),
            )
            .child(
                Button::new("decrease")
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Icon)
                    .accessibility_label("Decrease")
                    .icon_start(Icon::new(IconName::Minus)),
            )
    }
}
