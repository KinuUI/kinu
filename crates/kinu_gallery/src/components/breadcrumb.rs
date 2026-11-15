use crate::ui::breadcrumb::{Breadcrumb, Step};
use gpui::{Context, IntoElement, Render, Window};

pub struct BreadcrumbPreview;
impl BreadcrumbPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for BreadcrumbPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("trail")
            .step(Step::link("home", "https://example.com/", "Home"))
            .step(Step::link("docs", "https://example.com/docs", "Docs"))
            .step(Step::current("page", "Breadcrumb"))
    }
}
