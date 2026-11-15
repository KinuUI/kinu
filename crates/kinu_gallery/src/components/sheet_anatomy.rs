use crate::ui::button::{Button, ButtonVariant};
use crate::ui::sheet::Sheet;
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    Sheet::new("sheet", false, "Are you absolutely sure?")
        .trigger(
            Button::new("sheet-trigger")
                .variant(ButtonVariant::Outline)
                .label("Open"),
        )
        .description("This action cannot be undone.")
}
