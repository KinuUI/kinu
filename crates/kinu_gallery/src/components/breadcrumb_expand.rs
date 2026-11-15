use crate::ui::breadcrumb::{Breadcrumb, CollapsedStep, Step};
use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{Button, ColorScheme};

pub struct BreadcrumbExpandPreview {
    expanded: bool,
}
impl BreadcrumbExpandPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { expanded: false }
    }
}
impl Render for BreadcrumbExpandPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let expand = cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
            this.expanded = true;
            cx.notify();
        });
        let collapse = cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
            this.expanded = false;
            cx.notify();
        });
        let mut trail = Breadcrumb::new("expandable-trail")
            .step(Step::link("home", "https://example.com/", "Home"))
            .step(Step::link(
                "docs",
                "https://example.com/docs",
                "Documentation",
            ))
            .step(Step::link(
                "blocks",
                "https://example.com/docs/blocks",
                "Building blocks",
            ))
            .step(Step::link(
                "navigation",
                "https://example.com/docs/navigation",
                "Navigation",
            ))
            .step(Step::link(
                "components",
                "https://example.com/docs/components",
                "Components",
            ))
            .step(Step::current("page", "Breadcrumb"));
        if !self.expanded {
            trail = trail.collapsed(move |_, _, _| {
                CollapsedStep::action("show-path", "Show full path", move |event, window, cx| {
                    expand(event, window, cx)
                })
            });
        }
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.))
            .child(trail)
            .children(self.expanded.then(|| {
                Button::new("collapse-path")
                    .accessibility_label("Collapse again")
                    .font_family(tokens.typography.family.clone())
                    .font_variations(tokens.typography.normal.variations())
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .text_color(gpui::Hsla::from(colors.muted_foreground))
                    .underline()
                    .focus_visible({
                        let __theme_colors_brand = colors.brand;
                        move |style| {
                        style.outline_width(px(1.)).outline_color(gpui::Hsla::from(__theme_colors_brand))
                    }
                    })
                    .on_click(move |event, window, cx| collapse(event, window, cx))
                    .child("Collapse again")
            }))
    }
}
