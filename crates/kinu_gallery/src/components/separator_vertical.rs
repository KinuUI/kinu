use crate::theme::Theme;
use crate::ui::separator::Separator;
use gpui::{Context, IntoElement, Orientation, Render, Window, div, prelude::*};
use kinu_ui::SeparatorKind;

pub struct VerticalSeparatorPreview;
impl VerticalSeparatorPreview {
    pub fn new() -> Self { Self }
}
impl Render for VerticalSeparatorPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        div().flex().h_9().items_center().gap_4()
            .font_family(theme.font_sans).text_color(theme.foreground)
            .child("Projects")
            .child(Separator::new("projects-activity").orientation(Orientation::Vertical).kind(SeparatorKind::Decorative))
            .child("Activity")
            .child(Separator::new("activity-settings").orientation(Orientation::Vertical).kind(SeparatorKind::Decorative))
            .child("Settings")
    }
}
