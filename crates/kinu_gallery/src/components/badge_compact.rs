use crate::ui::badge::{Badge, BadgeColor, BadgeVariant};
use crate::ui::utils::presentation::ControlSize;
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;
pub struct CompactBadgePreview;
impl CompactBadgePreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for CompactBadgePreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children(BadgeColor::ALL.into_iter().map(|color| {
                Badge::new(format!("{color:?}"))
                    .variant(BadgeVariant::Solid)
                    .color(color)
                    .size(ControlSize::Compact)
            }))
    }
}
