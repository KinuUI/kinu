use crate::theme::Theme;
use crate::ui::separator::Separator;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct HorizontalSeparatorExample;
impl HorizontalSeparatorExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for HorizontalSeparatorExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        div().w_full().flex().flex_col().gap(px(16.))
            .font_family(theme.font_sans).text_size(px(14.)).line_height(px(20.)).text_color(theme.foreground)
            .child(div().flex().flex_col().gap(px(4.))
                .child(div().font_weight(gpui::FontWeight::MEDIUM).line_height(gpui::relative(1.)).child("Kinu"))
                .child(div().text_color(theme.muted_foreground).child("The Foundation for your Design System")))
            .child(Separator::new("content-separator"))
            .child("A set of beautifully designed components that you can customize, extend, and build on.")
    }
}
