use gpui::{IntoElement, prelude::*};
use kinu_ui::{
    Select, SelectGroup, SelectGroupLabel, SelectIcon, SelectItem, SelectItemIndicator,
    SelectItemText, SelectList, SelectPopup, SelectPositioner, SelectScrollDownArrow,
    SelectScrollUpArrow, SelectSeparator, SelectTrigger, SelectValue, Selection,
};

pub fn anatomy() -> impl IntoElement {
    Select::new("fruit", Selection::Single(None::<&'static str>), false)
        .accessibility_label("Fruit")
        .trigger(
            SelectTrigger::new("fruit-trigger")
                .child(SelectValue::new("Select fruit"))
                .child(SelectIcon::new().child("⌄")),
        )
        .positioner(SelectPositioner::new())
        .popup(SelectPopup::new("fruit-popup"))
        .list(SelectList::new("fruit-list"))
        .scroll_up_arrow(
            SelectScrollUpArrow::new("scroll-up")
                .absolute()
                .top(gpui::px(0.))
                .child("▴"),
        )
        .scroll_down_arrow(
            SelectScrollDownArrow::new("scroll-down")
                .absolute()
                .bottom(gpui::px(0.))
                .child("▾"),
        )
        .group(
            SelectGroup::new("fruits")
                .label(SelectGroupLabel::new("Fruits"))
                .item(SelectItem::new("pear", "pear", "Pear").child(SelectItemText::new())),
        )
        .separator(SelectSeparator::new("section-divider"))
        .item(
            SelectItem::new("apple", "apple", "Apple")
                .child(SelectItemIndicator::new().child("✓"))
                .child(SelectItemText::new()),
        )
}
