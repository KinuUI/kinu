use gpui::{IntoElement, prelude::*};
use kinu_ui::{CheckboxGroup, CheckboxGroupItem, CheckboxGroupParent};

pub fn anatomy() -> impl IntoElement {
    CheckboxGroup::new("apples", vec!["fuji"])
        .accessibility_label("Apples")
        .parent(CheckboxGroupParent::new("all").child("Apples"))
        .item(CheckboxGroupItem::new("fuji", "fuji").child("Fuji"))
        .item(CheckboxGroupItem::new("gala", "gala").child("Gala"))
}
