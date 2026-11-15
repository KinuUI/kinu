use crate::theme::Theme;
use crate::ui::separator::Separator;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};

pub struct SeparatorPreview;
impl SeparatorPreview {
    pub fn new() -> Self { Self }
}
impl Render for SeparatorPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        div().w_full().flex().flex_col().gap_4()
            .font_family(theme.font_sans).text_color(theme.foreground)
            .child("Workspace")
            .child(div().text_color(theme.muted_foreground).child("Projects, notes, and activity in one place."))
            .child(Separator::new("workspace-boundary"))
            .child("Recently updated")
    }
}
