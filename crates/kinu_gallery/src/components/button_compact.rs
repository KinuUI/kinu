use crate::ui::button::{Button, ButtonVariant};
use crate::ui::utils::presentation::ControlSize;
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct CompactButtonsPreview;

impl CompactButtonsPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for CompactButtonsPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(
                Button::new("primary")
                    .label("Primary")
                    .size(ControlSize::Compact)
                    .on_click(|_, _, _| {}),
            )
            .child(
                Button::new("secondary")
                    .label("Secondary")
                    .size(ControlSize::Compact)
                    .variant(ButtonVariant::Secondary)
                    .on_click(|_, _, _| {}),
            )
            .child(
                Button::new("tertiary")
                    .label("Tertiary")
                    .size(ControlSize::Compact)
                    .variant(ButtonVariant::Tertiary)
                    .on_click(|_, _, _| {}),
            )
            .child(
                Button::new("ghost")
                    .label("Ghost")
                    .size(ControlSize::Compact)
                    .variant(ButtonVariant::Ghost)
                    .on_click(|_, _, _| {}),
            )
            .child(
                Button::new("destructive")
                    .label("Destructive")
                    .size(ControlSize::Compact)
                    .variant(ButtonVariant::Destructive)
                    .on_click(|_, _, _| {}),
            )
    }
}
