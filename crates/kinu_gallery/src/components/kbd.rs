use crate::ui::kbd::{Kbd, KbdGroup};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicKbdExample;
impl BasicKbdExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicKbdExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .child(
                KbdGroup::new()
                    .child(Kbd::new().child("⌘"))
                    .child(Kbd::new().child("⇧"))
                    .child(Kbd::new().child("⌥"))
                    .child(Kbd::new().child("⌃")),
            )
            .child(
                KbdGroup::new()
                    .child(Kbd::new().child("Ctrl"))
                    .child("+")
                    .child(Kbd::new().child("B")),
            )
    }
}
