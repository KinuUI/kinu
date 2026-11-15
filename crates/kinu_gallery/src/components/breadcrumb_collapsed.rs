use crate::ui::breadcrumb::{Breadcrumb, CollapsedStep, Step};
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_menu_with_trigger};
use gpui::{App, Context, ElementId, IntoElement, Render, Styled, Window};
use kinu_ui::MenuItem;

const DESTINATIONS: [(&str, &str, &str); 5] = [
    ("home", "Home", "https://example.com/"),
    ("docs", "Documentation", "https://example.com/docs"),
    (
        "blocks",
        "Building blocks",
        "https://example.com/docs/blocks",
    ),
    (
        "navigation",
        "Navigation",
        "https://example.com/docs/navigation",
    ),
    (
        "components",
        "Components",
        "https://example.com/docs/components",
    ),
];
fn navigate(id: &ElementId, _: &mut Window, cx: &mut App) {
    let (_, _, url) = DESTINATIONS
        .iter()
        .find(|(key, _, _)| ElementId::from(*key) == *id)
        .expect("breadcrumb menu item must refer to a declared destination");
    cx.open_url(url);
}
pub struct BreadcrumbCollapsedPreview {
    open: bool,
}
impl BreadcrumbCollapsedPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { open: false }
    }
}
impl Render for BreadcrumbCollapsedPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.open;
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
                .step(Step::current("page", "Breadcrumb"))
                .collapsed(move |hidden, _, _| {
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
        trail
    }
}
