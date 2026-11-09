use crate::ui::button::{ButtonSize, ButtonVariant, button_variants};
use gpui::{Context, Window, prelude::*};
use gpui::{Link, Refineable};

#[derive(Default)]
pub struct ButtonAsLinkExample;
impl ButtonAsLinkExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonAsLinkExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        {
            let presentation =
                button_variants(ButtonVariant::Secondary, ButtonSize::Sm, window, cx);
            let mut link = Link::new("login", "https://example.com/login")
                .child(gpui::text!("Login"))
                .hover(|_| presentation.hover)
                .focus_visible(|_| presentation.focus)
                .active(|_| presentation.active);
            link.style().refine(&presentation.base);
            link
        }
    }
}
