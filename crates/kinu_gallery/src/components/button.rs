use crate::ui::button::{Button, ButtonIconStyle, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

pub struct ButtonPreview;

impl ButtonPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for ButtonPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        Button::new("primary")
                            .label("Primary")
                            .on_click(|_, _, _| {}),
                    )
                    .child(
                        Button::new("secondary")
                            .label("Secondary")
                            .variant(ButtonVariant::Secondary)
                            .on_click(|_, _, _| {}),
                    )
                    .child(
                        Button::new("tertiary")
                            .label("Tertiary")
                            .variant(ButtonVariant::Tertiary)
                            .on_click(|_, _, _| {}),
                    )
                    .child(
                        Button::new("ghost")
                            .label("Ghost")
                            .variant(ButtonVariant::Ghost)
                            .on_click(|_, _, _| {}),
                    )
                    .child(
                        Button::new("destructive")
                            .label("Destructive")
                            .variant(ButtonVariant::Destructive)
                            .on_click(|_, _, _| {}),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new("new-item")
                            .label("New item")
                            .variant(ButtonVariant::Secondary)
                            .leading_icon(|style| plus_icon(style.clone()).into_any_element())
                            .on_click(|_, _, _| {}),
                    )
                    .child(
                        Button::new("add")
                            .label("Add item")
                            .variant(ButtonVariant::Tertiary)
                            .icon_only(true)
                            .leading_icon(|style| plus_icon(style.clone()).into_any_element())
                            .on_click(|_, _, _| {}),
                    ),
            )
    }
}

fn plus_icon(style: ButtonIconStyle) -> impl IntoElement {
    Icon::new(IconName::Plus)
        .stroke_width(style.stroke_width)
        .size(f32::from(style.size))
}
