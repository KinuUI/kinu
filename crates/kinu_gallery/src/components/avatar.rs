use crate::ui::avatar::Avatar;
use gpui::{Context, Render, Window, prelude::*};

pub struct BasicAvatarExample;

impl BasicAvatarExample {
    pub fn new() -> Self {
        Self
    }
}

impl Render for BasicAvatarExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Avatar::new("avatar")
            .image(
                "https://avatars.githubusercontent.com/u/72184287?v=4",
            )
            .accessibility_label("okao")
            .fallback("O")
    }
}
