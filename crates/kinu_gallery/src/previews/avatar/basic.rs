use gpui::{Context, Hsla, IntoElement, ObjectFit, Oklcha, Render, Window, div, prelude::*, px};
use kinu_ui::{Avatar, AvatarFallback, AvatarImage, ColorScheme};
use std::time::Duration;

const IMAGE_URL: &str =
    "https://images.unsplash.com/photo-1543610892-0b1f7e6d8ac1?w=128&h=128&dpr=2&q=80";

pub struct BasicAvatar;
impl BasicAvatar {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicAvatar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.269 } else { 0.922 }, 0., 0., 1.).into();
        div()
            .flex()
            .gap(px(16.))
            .child(
                avatar("profile", "Lee Taylor", foreground, background)
                    .image(
                        AvatarImage::new(IMAGE_URL)
                            .object_fit(ObjectFit::Cover)
                            .size_full(),
                    )
                    .fallback(
                        AvatarFallback::new()
                            .delay(Duration::from_millis(600))
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.))
                            .child("LT"),
                    ),
            )
            .child(avatar("initials", "Lee Taylor initials", foreground, background).child("LT"))
    }
}

fn avatar(id: &'static str, label: &'static str, foreground: Hsla, background: Hsla) -> Avatar {
    Avatar::new(id)
        .accessibility_label(label)
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .overflow_hidden()
        .text_size(px(14.))
        .line_height(px(14.))
        .font_weight(gpui::FontWeight::NORMAL)
        .text_color(foreground)
        .bg(background)
}
