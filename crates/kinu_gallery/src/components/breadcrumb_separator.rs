use crate::ui::breadcrumb::{Breadcrumb, Step};
use gpui::{Context, IntoElement, ParentElement, Render, Window, div};

pub struct BreadcrumbSeparatorPreview;
impl BreadcrumbSeparatorPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for BreadcrumbSeparatorPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("custom-trail")
            .separator(|| div().child("/").into_any_element())
            .step(Step::link("home", "https://example.com/", "Home"))
            .step(Step::link("docs", "https://example.com/docs", "Docs"))
            .step(Step::current("page", "Breadcrumb"))
    }
}
