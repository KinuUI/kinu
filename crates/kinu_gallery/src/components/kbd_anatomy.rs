use crate::ui::kbd::{Kbd, KbdGroup};
use gpui::{IntoElement, prelude::*};

pub fn anatomy() -> impl IntoElement {
    KbdGroup::new()
        .child(Kbd::new().child("Ctrl"))
        .child("+")
        .child(Kbd::new().child("B"))
}
