use crate::ui::badge::{Badge, BadgeColor, BadgeVariant};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;
pub struct DotBadgePreview;
impl DotBadgePreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for DotBadgePreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children(BadgeColor::ALL.into_iter().map(|color| {
                Badge::new(format!("{color:?}"))
                    .variant(BadgeVariant::Dot)
                    .color(color)
            }))
    }
}
