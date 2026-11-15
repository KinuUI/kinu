use crate::ui::toggle::{Toggle, ToggleVariant};
use gpui::{Context, Render, Window, prelude::*};
pub struct OutlineToggleExample {
    pressed: bool,
}
impl OutlineToggleExample {
    pub fn new() -> Self {
        Self { pressed: false }
    }
}
impl Render for OutlineToggleExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Toggle::new("bold", self.pressed)
            .variant(ToggleVariant::Outline)
            .accessibility_label("Bold")
            .child("Bold")
            .on_change(cx.listener(|this, pressed: &bool, _, cx| {
                this.pressed = *pressed;
                cx.notify();
            }))
    }
}
