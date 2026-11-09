use gpui::IntoElement;
use kinu_ui::{Field, FieldLabel, RadioGroup, RadioItem};

pub fn anatomy() -> impl IntoElement {
    RadioGroup::new("apples", Some("fuji"))
        .accessibility_label("Best apple")
        .item(
            Field::new("fuji-field", RadioItem::new("fuji", "fuji")).label(FieldLabel::new("Fuji")),
        )
        .item(
            Field::new("gala-field", RadioItem::new("gala", "gala")).label(FieldLabel::new("Gala")),
        )
}
