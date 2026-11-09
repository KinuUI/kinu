use crate::ui::button::{Button, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Window, prelude::*};
use gpui::{div, px};

#[derive(Default)]
pub struct ButtonWithIconExample;
impl ButtonWithIconExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonWithIconExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap(px(8.))
            .child(
                Button::new("branch")
                    .variant(ButtonVariant::Outline)
                    .icon_start(Icon::new(IconName::GitBranch))
                    .child(gpui::text!("New Branch")),
            )
            .child(
                Button::new("fork")
                    .variant(ButtonVariant::Outline)
                    .child(gpui::text!("Fork"))
                    .icon_end(Icon::new(IconName::GitFork)),
            )
    }
}
