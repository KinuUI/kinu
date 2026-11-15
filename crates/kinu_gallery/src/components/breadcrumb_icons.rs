use crate::ui::breadcrumb::{Breadcrumb, Step};
use crate::ui::icon::IconName;
use gpui::{Context, IntoElement, Render, Window};

pub struct BreadcrumbIconsPreview;
impl BreadcrumbIconsPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for BreadcrumbIconsPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("project-trail")
            .step(Step::link("home", "https://example.com/", "Home").icon_only(IconName::Home))
            .step(
                Step::link("projects", "https://example.com/projects", "Projects")
                    .icon(IconName::Folder),
            )
            .step(
                Step::link("website", "https://example.com/projects/website", "Website")
                    .icon(IconName::Globe),
            )
            .step(
                Step::link(
                    "design",
                    "https://example.com/projects/website/design",
                    "Design",
                )
                .icon(IconName::Palette),
            )
            .step(Step::current("page", "Roadmap.md").icon(IconName::FileText))
    }
}
