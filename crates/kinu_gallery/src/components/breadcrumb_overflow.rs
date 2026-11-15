use crate::ui::breadcrumb::{Breadcrumb, CollapsedStep, Step};
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_menu_with_trigger};
use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use gpui::{App, Context, ElementId, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{ColorScheme, MenuItem};

const DESTINATIONS: [(&str, &str, &str); 5] = [
    ("home", "Home", "https://example.com/"),
    ("projects", "Projects", "https://example.com/projects"),
    ("website", "Website", "https://example.com/projects/website"),
    (
        "design",
        "Design",
        "https://example.com/projects/website/design",
    ),
    (
        "drafts",
        "Drafts",
        "https://example.com/projects/website/design/drafts",
    ),
];
fn navigate(id: &ElementId, _: &mut Window, cx: &mut App) {
    let (_, _, url) = DESTINATIONS
        .iter()
        .find(|(key, _, _)| ElementId::from(*key) == *id)
        .expect("breadcrumb menu item must refer to a declared destination");
    cx.open_url(url);
}
pub struct BreadcrumbOverflowPreview {
    open: bool,
    width: gpui::Pixels,
}
impl BreadcrumbOverflowPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            width: px(340.),
        }
    }
}
impl Render for BreadcrumbOverflowPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.open;
        let resize = cx.listener(|this, width: &gpui::Pixels, _, cx| {
            this.width = *width;
            cx.notify();
        });
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let mut trail = Breadcrumb::new("collapsed-trail");
        for (id, label, url) in DESTINATIONS {
            trail = trail.step(Step::link(id, url, label));
        }
        let trail =
            trail
                .step(Step::current("page", "Roadmap.md"))
                .collapse(move |hidden, _, _| {
                    let description = format!("Show {} hidden steps", hidden.len());
                    CollapsedStep::menu(
                        "hidden-steps",
                        description.clone(),
                        open,
                        move |trigger, window, cx| {
                            let items = hidden.into_iter().map(|step| {
                                MenuItem::new(
                                    (step.id().clone(), "command"),
                                    step.id().clone(),
                                    step.label().clone(),
                                )
                            });
                            dropdown_menu_with_trigger(
                                "hidden-menu",
                                open,
                                trigger,
                                DropdownStyle::current(cx),
                                window,
                                cx,
                            )
                            .content(gpui::div().w_auto().min_w(gpui::px(128.)))
                            .items(items)
                            .on_invoke(navigate)
                            .on_open_change(move |open, _, window, cx| change(&open, window, cx))
                        },
                    )
                    .tooltip(description)
                });
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let frame = div()
            .relative()
            .w(self.width)
            .max_w_full()
            .rounded(px(8.))
            .border_1()
            .border_dashed()
            .border_color(gpui::Hsla::from(colors.border))
            .px(px(8.))
            .py(px(4.))
            .child(trail)
            .child(
                kinu_ui::ResizeHandle::new(
                    "trail-resize",
                    self.width,
                    kinu_ui::ResizeLimits::new(px(200.), px(560.)),
                )
                .accessibility_label("Resize breadcrumb")
                .step(px(20.))
                .pointer_multiplier(2.)
                .absolute()
                .right(px(-6.))
                .top(gpui::relative(0.5))
                .translate_y(gpui::relative(-0.5))
                .w(px(12.))
                .h(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(gpui::Hsla::from(colors.background))
                .focus_style(
                    gpui::StyleRefinement::default()
                        .outline_width(px(1.))
                        .outline_color(gpui::Hsla::from(colors.brand)),
                )
                .child(div().w(px(4.)).h(px(20.)).rounded_full().bg(gpui::Hsla::from(colors.muted_foreground)))
                .on_change(move |width, _, window, cx| resize(&width, window, cx)),
            );
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(frame)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(gpui::Hsla::from(colors.muted_foreground))
                    .child("Drag the edge to resize"),
            )
    }
}
