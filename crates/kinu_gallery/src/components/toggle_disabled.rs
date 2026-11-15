use crate::ui::toggle::{Toggle, ToggleVariant};
use gpui::{Context, Render, Window, div, prelude::*, px};
pub struct DisabledToggleExample;
impl DisabledToggleExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for DisabledToggleExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().gap(px(8.)).children(
            [
                ("default-off", ToggleVariant::Default, false),
                ("default-on", ToggleVariant::Default, true),
                ("outline-off", ToggleVariant::Outline, false),
                ("outline-on", ToggleVariant::Outline, true),
            ]
            .map(|(id, variant, pressed)| {
                Toggle::new(id, pressed)
                    .variant(variant)
                    .disabled(true)
                    .accessibility_label("Bold")
                    .child("Bold")
            }),
        )
    }
}
