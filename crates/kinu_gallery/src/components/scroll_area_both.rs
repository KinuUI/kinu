use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::scroll_area::scroll_area;
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{ColorScheme, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};

pub struct ScrollAreaBothPreview;
impl ScrollAreaBothPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for ScrollAreaBothPreview {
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
        let cities = [
            "Amsterdam",
            "Berlin",
            "Copenhagen",
            "Dublin",
            "Helsinki",
            "Lisbon",
            "London",
            "Madrid",
            "Oslo",
            "Paris",
            "Prague",
            "Stockholm",
            "Vienna",
            "Warsaw",
            "Zurich",
        ];
        let header = div()
            .flex()
            .flex_none()
            .border_b_1()
            .border_color(gpui::Hsla::from(colors.border))
            .child(div().flex_none().w(px(128.)).p(px(12.)).child("City"))
            .children(
                months
                    .into_iter()
                    .map(|month| div().flex_none().w(px(104.)).p(px(12.)).child(month)),
            );
        let rows = cities.into_iter().enumerate().map(|(row, city)| {
            div()
                .flex()
                .flex_none()
                .border_b_1()
                .border_color(gpui::Hsla::from(colors.border))
                .child(div().flex_none().w(px(128.)).p(px(12.)).child(city))
                .children((0..12).map(move |col| {
                    div()
                        .flex_none()
                        .w(px(104.))
                        .p(px(12.))
                        .child(format!("{}", ((row + 3) * (col + 7) * 37) % 900 + 100))
                }))
        });
        let viewport = ScrollAreaViewport::new()
            .accessibility_label("City metrics")
            .child(
                ScrollAreaContent::new()
                    .flex()
                    .flex_col()
                    .w(px(1376.))
                    .child(header)
                    .children(rows),
            );
        scroll_area(
            "city-metrics",
            viewport,
            ScrollAreaAxes::Both,
            window,
            cx,
        )
        .w(px(560.))
        .max_w_full()
        .h(px(320.))
        .font_family(tokens.typography.family.clone())
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(gpui::Hsla::from(colors.foreground))
    }
}
