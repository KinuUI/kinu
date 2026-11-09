use gpui::{Context, Window, prelude::*, px, rgb};
use kinu_ui::{Button, ColorScheme};

/// A minimally styled button using the surrounding color scheme.
#[derive(Default)]
pub struct BasicButton;

impl BasicButton {
    pub fn new() -> Self {
        Self
    }
}

impl Render for BasicButton {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground = rgb(if dark { 0xffffff } else { 0x0a0a0a });
        let background = rgb(if dark { 0x0a0a0a } else { 0xffffff });
        let hover = rgb(if dark { 0x262626 } else { 0xf5f5f5 });
        let active = rgb(if dark { 0x404040 } else { 0xe5e5e5 });
        Button::new("submit")
            .accessibility_label("Submit")
            .h(px(32.))
            .px(px(12.))
            .gap(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .rounded(px(0.))
            .border_color(foreground)
            .bg(background)
            .text_color(foreground)
            .font_family(".SystemUIFont")
            .font_weight(gpui::FontWeight::NORMAL)
            .text_size(px(14.))
            .line_height(gpui::relative(1.))
            .whitespace_nowrap()
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active))
            .focus_visible(move |style| {
                style.border_color(foreground).shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), foreground.into()).spread_radius(px(1.)),
                ])
            })
            .child("Submit")
    }
}
