use gpui::{IntoElement, ParentElement, div};
use kinu_ui::{Combobox, ComboboxItem, Input};
pub fn anatomy() -> impl IntoElement {
    Combobox::new("combobox", None, "", false)
        .input(Input::new("input", "").accessibility_label("Choose an option"))
        .content(div())
        .item(ComboboxItem::new("apple", "apple", "Apple").content(div().child("Apple")))
}
