use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Window, prelude::*};
use gpui::{div, px};

#[derive(Default)]
pub struct ButtonDemoExample;
impl ButtonDemoExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonDemoExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                Button::new("button")
                    .variant(ButtonVariant::Outline)
                    .child(gpui::text!("Button")),
            )
            .child(
                Button::new("submit")
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Icon)
                    .accessibility_label("Submit")
                    .child(Icon::new(IconName::ArrowUp)),
            )
    }
}
