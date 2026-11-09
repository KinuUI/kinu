use gpui::{
    Context, Hsla, IntoElement, Link, Oklcha, Orientation, Render, Window, div, prelude::*, px,
};
use kinu_ui::{ColorScheme, Separator, SeparatorKind};

pub struct BasicSeparator;
impl BasicSeparator {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicSeparator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let line: Hsla = Oklcha::new(if dark { 0.371 } else { 0.87 }, 0., 0., 1.).into();
        div()
            .flex()
            .gap(px(16.))
            .whitespace_nowrap()
            .children(
                ["Home", "Pricing", "Blog", "Support"].map(|label| link(label, foreground, line)),
            )
            .child(
                Separator::new(
                    "navigation-boundary",
                    Orientation::Vertical,
                    SeparatorKind::Semantic,
                )
                .w(px(1.))
                .flex_none()
                .bg(line),
            )
            .children(["Log in", "Sign up"].map(|label| link(label, foreground, line)))
    }
}

fn link(label: &'static str, foreground: Hsla, decoration: Hsla) -> Link {
    Link::new(label, "#")
        .flex_none()
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(gpui::FontWeight::NORMAL)
        .text_color(foreground)
        .hover(move |style| style.underline().text_decoration_color(decoration))
        .focus_visible(move |style| {
            style
                .outline_width(px(2.))
                .outline_offset(px(2.))
                .outline_color(foreground)
        })
        .on_click(|_, window, _| window.prevent_default())
        .child(label)
}
