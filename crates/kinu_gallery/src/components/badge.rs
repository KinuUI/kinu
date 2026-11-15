use crate::ui::badge::{Badge, BadgeColor, BadgeVariant};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;
pub struct BadgePreview;
impl BadgePreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for BadgePreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children(BadgeColor::ALL.into_iter().map(|color| {
                Badge::new(format!("{color:?}"))
                    .variant(BadgeVariant::Solid)
                    .color(color)
            }))
    }
}
