use gpui::IntoElement;
use kinu_ui::{Field, FieldDescription, FieldError, FieldErrorMatch, FieldLabel, Input};

pub fn anatomy() -> impl IntoElement {
    Field::new("name-field", Input::new("name", "").placeholder("Required"))
        .label(FieldLabel::new("Name"))
        .required("Please enter your name")
        .error(FieldError::new(FieldErrorMatch::ValueMissing))
        .description(FieldDescription::new("Visible on your profile"))
}
