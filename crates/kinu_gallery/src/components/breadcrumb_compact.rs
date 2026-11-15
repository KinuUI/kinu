use crate::ui::breadcrumb::{Breadcrumb, Step};
use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use gpui::{Context, IntoElement, Render, Window};

pub struct BreadcrumbCompactPreview;
impl BreadcrumbCompactPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for BreadcrumbCompactPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("compact-trail")
            .tokens(ComponentTheme {
                size: ControlSize::Compact,
                ..ComponentTheme::current(cx)
            })
            .step(Step::link("home", "https://example.com/", "Home"))
            .step(Step::link("docs", "https://example.com/docs", "Docs"))
            .step(Step::current("page", "Breadcrumb"))
    }
}
