use crate::ui::breadcrumb::{Breadcrumb, Step};
use gpui::{Context, IntoElement, Render, Window};

pub struct BreadcrumbLongPreview;
impl BreadcrumbLongPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for BreadcrumbLongPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("report-trail")
            .step(Step::link("home", "https://example.com/", "Home"))
            .step(Step::link(
                "quarterly-report",
                "https://example.com/reports/q3",
                "Quarterly revenue by region and product line, 2026",
            ))
            .step(Step::current("summary", "Summary"))
    }
}
