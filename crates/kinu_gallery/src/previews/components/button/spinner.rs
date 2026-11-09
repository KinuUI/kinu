use crate::ui::button::{Button, ButtonVariant, IconSpacing};
use crate::ui::spinner::Spinner;
use gpui::{Context, Window, prelude::*};
use gpui::{div, px};

#[derive(Default)]
pub struct ButtonSpinnerExample;
impl ButtonSpinnerExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonSpinnerExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap(px(8.))
            .child(
                Button::new("generating")
                    .variant(ButtonVariant::Outline)
                    .disabled(true)
                    .icon_start(Spinner::new("loading"))
                    .child(gpui::text!("Generating")),
            )
            .child(
                Button::new("downloading")
                    .variant(ButtonVariant::Secondary)
                    .disabled(true)
                    .child(gpui::text!("Downloading"))
                    .icon_end(Spinner::new("loading"))
                    .icon_spacing(IconSpacing::InlineStart),
            )
    }
}
