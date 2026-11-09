use gpui::{IntoElement, div, prelude::*, px};
use kinu_ui::{CheckState, Checkbox};

pub fn anatomy() -> impl IntoElement {
    Checkbox::new("notifications", CheckState::Checked)
        .accessibility_label("Notifications")
        .child(div().size(px(16.)).child("✓"))
}
