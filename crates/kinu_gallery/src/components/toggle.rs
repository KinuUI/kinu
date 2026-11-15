use crate::ui::toggle::Toggle;
use gpui::{Context, Render, Window, prelude::*};
pub struct BasicToggleExample {
    pressed: bool,
}
impl BasicToggleExample {
    pub fn new() -> Self {
        Self { pressed: false }
    }
}
impl Render for BasicToggleExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Toggle::new("bold", self.pressed)
            .accessibility_label("Bold")
            .child("Bold")
            .on_change(cx.listener(|this, pressed: &bool, _, cx| {
                this.pressed = *pressed;
                cx.notify();
            }))
    }
}
