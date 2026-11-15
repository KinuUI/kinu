use crate::ui::avatar::{Avatar, AvatarSize};
use gpui::{Context, Render, Window, div, prelude::*, px};

pub struct AvatarSizesExample;

impl AvatarSizesExample {
    pub fn new() -> Self {
        Self
    }
}

impl Render for AvatarSizesExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_center().gap(px(12.)).children(
            [
                ("small", AvatarSize::Sm),
                ("default", AvatarSize::Default),
                ("large", AvatarSize::Lg),
            ]
            .map(|(id, size)| {
                Avatar::new(id)
                    .size(size)
                    .accessibility_label("okao")
                    .fallback("O")
            }),
        )
    }
}
