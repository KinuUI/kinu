use crate::ui::button::{Button, ButtonVariant};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct LoadingButtonsPreview;

impl LoadingButtonsPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for LoadingButtonsPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap(px(8.))
            .child(
                Button::new("loading-primary")
                    .label("Save changes")
                    .loading(true),
            )
            .child(
                Button::new("loading-secondary")
                    .label("Save changes")
                    .variant(ButtonVariant::Secondary)
                    .loading(true),
            )
    }
}
