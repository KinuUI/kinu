use gpui::IntoElement;
use kinu_ui::{Field, FieldLabel, OtpField};

pub fn anatomy() -> impl IntoElement {
    Field::new(
        "verification-code-field",
        OtpField::new("verification-code", "", 6),
    )
    .label(FieldLabel::new("Verification code"))
}
