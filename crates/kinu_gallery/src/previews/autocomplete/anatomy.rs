use gpui::{IntoElement, div, prelude::*};
use kinu_ui::{Autocomplete, AutocompleteItem, Input};
pub fn anatomy() -> impl IntoElement {
    Autocomplete::new("autocomplete", "", false)
        .input(Input::new("input", "").accessibility_label("Search tags"))
        .content(div())
        .item(AutocompleteItem::new("feature", "feature").content(div().child("feature")))
}
