use gpui::{IntoElement, prelude::*};
use kinu_ui::{
    Button, ButtonType, Field, FieldError, FieldErrorMatch, FieldLabel, Form, FormActions, Input,
};

pub fn anatomy() -> impl IntoElement {
    let actions = FormActions::new();
    Form::new("profile")
        .actions(&actions)
        .child(
            Field::new("name-field", Input::new("name", ""))
                .name("name")
                .label(FieldLabel::new("Name"))
                .required("Name is required")
                .error(FieldError::new(FieldErrorMatch::Invalid)),
        )
        .child(
            Button::new("submit")
                .button_type(ButtonType::Submit)
                .child("Submit"),
        )
}
