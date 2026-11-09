use gpui::{IntoElement, div, prelude::*};
use kinu_ui::{Button, TabItem, Tabs};

pub fn anatomy() -> impl IntoElement {
    Tabs::new("workspace", Some("overview"))
        .accessibility_label("Workspace")
        .list(div().flex())
        .item(TabItem::new(
            "overview",
            "overview",
            Button::new("overview-tab").child("Overview"),
            div().child("Workspace stats and activity."),
        ))
        .item(TabItem::new(
            "projects",
            "projects",
            Button::new("projects-tab").child("Projects"),
            div().child("Milestones and deadlines."),
        ))
}
