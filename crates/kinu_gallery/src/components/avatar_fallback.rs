use crate::ui::avatar::Avatar;
use gpui::{Context, Render, Window, prelude::*};

pub struct AvatarFallbackExample;

impl AvatarFallbackExample {
    pub fn new() -> Self {
        Self
    }
}

impl Render for AvatarFallbackExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Avatar::new("avatar")
            .accessibility_label("okao")
            .fallback("O")
    }
}
