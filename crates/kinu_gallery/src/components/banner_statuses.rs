use crate::ui::banner::{BannerContrast, BannerStatus, banner};
use crate::ui::utils::presentation::{ThemeScheme, TextRole, ComponentTheme};
use gpui::{Context, ElementId, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{BannerPlacement, ColorScheme};

pub struct BannerStatusesPreview;
impl BannerStatusesPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for BannerStatusesPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(match ColorScheme::current(window, cx) {
            ColorScheme::Light => ThemeScheme::Light,
            ColorScheme::Dark => ThemeScheme::Dark,
        });
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        let mut root = div()
            .grid()
            .grid_cols(if window.viewport_size().width >= px(640.) {
                2
            } else {
                1
            })
            .w_full()
            .max_w(px(560.))
            .gap_x(px(12.))
            .gap_y(px(20.));
        for (group, contrast) in [("low", BannerContrast::Low), ("high", BannerContrast::High)] {
            let mut column = div().flex().flex_col().gap(px(8.)).child(
                div()
                    .px(px(4.))
                    .font_family(tokens.typography.family.clone())
                    .font_variations(tokens.typography.normal.variations())
                    .text_size(px(caption.size))
                    .line_height(px(caption.line_height))
                    .text_color(gpui::Hsla::from(colors.muted_foreground))
                    .child(if contrast == BannerContrast::Low {
                        "Low contrast"
                    } else {
                        "High contrast"
                    }),
            );
            for (id, status, label) in [
                ("default", BannerStatus::Default, "Default"),
                ("info", BannerStatus::Info, "Info"),
                ("success", BannerStatus::Success, "Success"),
                ("warning", BannerStatus::Warning, "Warning"),
                ("error", BannerStatus::Error, "Error"),
            ] {
                column = column.child(
                    banner(
                        (ElementId::from(group), id),
                        true,
                        status,
                        contrast,
                        BannerPlacement::Inline,
                        window,
                        cx,
                    )
                    .title(label),
                );
            }
            root = root.child(column);
        }
        root
    }
}
