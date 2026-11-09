use gpui::{IntoElement, div, prelude::*};
use kinu_ui::{Meter, MeterValue};

pub fn anatomy() -> impl IntoElement {
    let value = MeterValue::new(24., 0., 100.);
    Meter::new("storage", value)
        .accessibility_label("Storage Used")
        .value_text("24%")
        .child(div().child("Storage Used"))
        .child(div().child("24%"))
        .child(div().child(div()))
}
