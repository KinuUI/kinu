use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Window, prelude::*};
use gpui::{div, px};

#[derive(Default)]
pub struct ButtonRoundedExample;
impl ButtonRoundedExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonRoundedExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap(px(8.))
            .child(
                Button::new("start")
                    .rounded_full()
                    .child(gpui::text!("Get Started")),
            )
            .child(
                Button::new("submit")
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Icon)
                    .rounded_full()
                    .accessibility_label("Submit")
                    .child(Icon::new(IconName::ArrowUp)),
            )
    }
}
