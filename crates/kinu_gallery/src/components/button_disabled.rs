use crate::ui::button::{Button, ButtonVariant};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct DisabledButtonsPreview;

impl DisabledButtonsPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for DisabledButtonsPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(Button::new("primary").label("Primary").disabled(true))
            .child(
                Button::new("secondary")
                    .label("Secondary")
                    .variant(ButtonVariant::Secondary)
                    .disabled(true),
            )
            .child(
                Button::new("tertiary")
                    .label("Tertiary")
                    .variant(ButtonVariant::Tertiary)
                    .disabled(true),
            )
            .child(
                Button::new("ghost")
                    .label("Ghost")
                    .variant(ButtonVariant::Ghost)
                    .disabled(true),
            )
            .child(
                Button::new("destructive")
                    .label("Destructive")
                    .variant(ButtonVariant::Destructive)
                    .disabled(true),
            )
    }
}
