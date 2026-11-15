use crate::ui::breadcrumb::{Breadcrumb, Step};
use gpui::{Context, IntoElement, Render, Window};

pub struct FlowBreadcrumbAnatomy;
impl FlowBreadcrumbAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowBreadcrumbAnatomy {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("navigation")
            .step(Step::link("docs", "https://example.com/docs", "Docs"))
            .step(Step::current("current", "Breadcrumb"))
    }
}
