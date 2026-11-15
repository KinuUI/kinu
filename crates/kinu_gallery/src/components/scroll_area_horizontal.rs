use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::scroll_area::{scroll_area, scroll_fade};
use gpui::{Axis, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{ColorScheme, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};

pub struct ScrollAreaHorizontalPreview;
impl ScrollAreaHorizontalPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for ScrollAreaHorizontalPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let months = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let content = ScrollAreaContent::new()
            .flex()
            .gap(px(8.))
            .p(px(12.))
            .children(months.into_iter().map(|month| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(112.))
                    .h(px(80.))
                    .border_1()
                    .border_color(gpui::Hsla::from(colors.border))
                    .rounded(px(tokens.shape.radii(&tokens).item))
                    .child(month)
            }));
        let viewport = scroll_fade(
            ScrollAreaViewport::new()
                .accessibility_label("Months")
                .child(content),
            Axis::Horizontal,
        );
        scroll_area(
            "months",
            viewport,
            ScrollAreaAxes::Horizontal,
            window,
            cx,
        )
        .w(px(560.))
        .max_w_full()
        .h(px(104.))
        .font_family(tokens.typography.family.clone())
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(gpui::Hsla::from(colors.foreground))
    }
}
