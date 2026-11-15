use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::scroll_area::{scroll_area, scroll_fade};
use gpui::{Axis, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{ColorScheme, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};

pub struct ScrollAreaFadePreview;
impl ScrollAreaFadePreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for ScrollAreaFadePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let rows = ScrollAreaContent::new()
            .flex()
            .flex_col()
            .p(px(12.))
            .children((0..24).map(|i| {
                div()
                    .flex_none()
                    .px(px(12.))
                    .py(px(8.))
                    .whitespace_nowrap()
                    .child(format!("v1.{}.0 — maintenance release", 23 - i))
            }));
        let viewport = scroll_fade(
            ScrollAreaViewport::new()
                .accessibility_label("Release history")
                .child(rows),
            Axis::Vertical,
        );
        scroll_area(
            "release-history",
            viewport,
            ScrollAreaAxes::Vertical,
            window,
            cx,
        )
        .w(px(288.))
        .h(px(256.))
        .border_1()
        .border_color(gpui::Hsla::from(colors.border))
        .rounded(px(tokens.shape.radii(&tokens).container))
        .font_family(tokens.typography.family.clone())
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(gpui::Hsla::from(colors.foreground))
    }
}
