use super::icon::{Icon, IconName};
use gpui::{Animation, AnimationExt, App, IntoElement, RenderOnce, Window, prelude::*};
use std::time::Duration;

#[derive(IntoElement)]
pub struct Spinner {
    id: gpui::ElementId,
}
impl Spinner {
    pub fn new(id: impl Into<gpui::ElementId>) -> Self {
        Self { id: id.into() }
    }
}
impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        gpui::div()
            .id(self.id)
            .role(gpui::Role::Status)
            .aria_label("Loading")
            .child(Icon::new(IconName::LoaderCircle).size(16.).with_animation(
                "spin",
                Animation::new(Duration::from_secs(1)).repeat(),
                |icon, delta| {
                    // The SVG rotates about its center while keeping its layout footprint.
                    icon.rotate(gpui::radians(delta * std::f32::consts::TAU))
                },
            ))
    }
}
