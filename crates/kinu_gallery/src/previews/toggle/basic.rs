use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, Oklcha, Render, Window, prelude::*, px};
use kinu_ui::{ColorScheme, Toggle};

pub struct BasicToggle {
    pressed: bool,
}
impl BasicToggle {
    pub fn new() -> Self {
        Self { pressed: false }
    }
}
impl Render for BasicToggle {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: gpui::Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let hover: gpui::Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: gpui::Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        Toggle::new("favorite", self.pressed)
            .accessibility_label("Favorite")
            .size(px(32.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_none()
            .text_color(foreground)
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active))
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(-1.))
                    .outline_color(foreground)
            })
            .child(
                Icon::new(if self.pressed {
                    IconName::HeartFilled
                } else {
                    IconName::HeartOutline
                })
                .size(16.),
            )
            .on_change(cx.listener(|this, pressed: &bool, _, cx| {
                this.pressed = *pressed;
                cx.notify();
            }))
    }
}
