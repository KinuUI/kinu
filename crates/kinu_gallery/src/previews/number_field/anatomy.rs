use gpui::{IntoElement, prelude::*};
use kinu_ui::{
    NumberField, NumberFieldGroup, NumberFieldInput, NumberFieldScrubArea, NumberFieldStepper,
};

pub fn anatomy() -> impl IntoElement {
    NumberField::new("amount", Some(100.))
        .accessibility_label("Amount")
        .scrub_area(NumberFieldScrubArea::new().child("Amount"))
        .group(NumberFieldGroup::new().flex())
        .decrement(NumberFieldStepper::new("Decrease amount").child("−"))
        .input(NumberFieldInput::new())
        .increment(NumberFieldStepper::new("Increase amount").child("+"))
}
