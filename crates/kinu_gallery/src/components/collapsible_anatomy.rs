use crate::ui::collapsible::{Collapsible, CollapsiblePanel, PanelRetention};
use gpui::{IntoElement, prelude::*};
use kinu_ui::Button;

pub fn anatomy() -> impl IntoElement {
    Collapsible::new(
        "details",
        false,
        Button::new("toggle-details").child("Toggle details"),
        CollapsiblePanel::new(PanelRetention::Unmount).child("Details"),
    )
}
