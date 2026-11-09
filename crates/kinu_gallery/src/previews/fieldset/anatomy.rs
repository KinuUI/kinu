use gpui::{IntoElement, prelude::*};
use kinu_ui::{Field, FieldLabel, Fieldset, FieldsetLegend, Input};

pub fn anatomy() -> impl IntoElement {
    Fieldset::new("billing-details")
        .legend(FieldsetLegend::new("Billing details"))
        .child(
            Field::new("company-field", Input::new("company", ""))
                .label(FieldLabel::new("Company")),
        )
        .child(
            Field::new("tax-id-field", Input::new("tax-id", "")).label(FieldLabel::new("Tax ID")),
        )
}
