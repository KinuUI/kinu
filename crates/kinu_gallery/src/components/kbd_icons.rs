use crate::ui::icon::{Icon, IconName};
use crate::ui::kbd::{Kbd, KbdGroup};
use gpui::{Context, IntoElement, Render, Window, prelude::*};

pub struct KbdIconsExample;
impl KbdIconsExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for KbdIconsExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        KbdGroup::new()
            .child(Kbd::new().icon(Icon::new(IconName::ArrowLeft)))
            .child(Kbd::new().icon(Icon::new(IconName::ArrowUp)))
            .child(Kbd::new().icon(Icon::new(IconName::ArrowDown)))
            .child(Kbd::new().icon(Icon::new(IconName::ArrowRight)))
    }
}
