use crate::theme::Theme;
use crate::ui::separator::Separator;
use gpui::{Context, IntoElement, Orientation, Render, Window, div, prelude::*, px};

pub struct VerticalMenuSeparatorExample;
impl VerticalMenuSeparatorExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for VerticalMenuSeparatorExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let item = |title: &'static str, description: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().font_weight(gpui::FontWeight::MEDIUM).child(title))
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(theme.muted_foreground)
                        .child(description),
                )
        };
        div()
            .flex()
            .items_center()
            .gap(px(if window.viewport_size().width >= px(768.) {
                16.
            } else {
                8.
            }))
            .font_family(theme.font_sans)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme.foreground)
            .child(item("Settings", "Manage preferences"))
            .child(Separator::new("settings-account-separator").orientation(Orientation::Vertical))
            .child(item("Account", "Profile & security"))
            .child(Separator::new("account-help-separator").orientation(Orientation::Vertical))
            .child(item("Help", "Support & docs"))
    }
}
