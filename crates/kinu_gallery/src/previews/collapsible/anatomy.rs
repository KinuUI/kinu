use gpui::{IntoElement, prelude::*};
use kinu_ui::{Button, Collapsible, CollapsiblePanel, PanelRetention};

pub fn anatomy() -> impl IntoElement {
    Collapsible::new(
        "details",
        false,
        Button::new("details-trigger").child("Details"),
        CollapsiblePanel::new(PanelRetention::KeepMounted).child("Additional information"),
    )
}
