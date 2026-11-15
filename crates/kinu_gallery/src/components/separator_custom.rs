use crate::theme::Theme;
use crate::ui::separator::Separator;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use kinu_ui::SeparatorKind;

pub struct CustomSeparatorPreview;
impl CustomSeparatorPreview {
    pub fn new() -> Self { Self }
}
impl Render for CustomSeparatorPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        div().w_full().flex().flex_col().gap_4()
            .font_family(theme.font_sans).text_color(theme.foreground)
            .child("A stronger visual boundary")
            .child(Separator::new("custom-boundary").kind(SeparatorKind::Decorative).h(px(2.)).bg(theme.foreground))
            .child("Dimensions and color remain editable in your project.")
    }
}
