use gpui::{IntoElement, prelude::*};
use kinu_ui::{
    Popover, PopoverArrow, PopoverClose, PopoverDescription, PopoverPopup, PopoverPositioner,
    PopoverTitle, PopoverTrigger,
};

pub fn anatomy() -> impl IntoElement {
    Popover::new("notification", false)
        .trigger(
            PopoverTrigger::new("notification-trigger")
                .accessibility_label("Notifications")
                .child("Notifications"),
        )
        .positioner(PopoverPositioner::new())
        .popup(
            PopoverPopup::new("notification-popup")
                .child(PopoverArrow::new("notification-arrow"))
                .child(
                    PopoverTitle::new("notification-title")
                        .accessibility_label("Notifications")
                        .child("Notifications"),
                )
                .child(
                    PopoverDescription::new("notification-description")
                        .accessibility_label("You are all caught up.")
                        .child("You are all caught up."),
                )
                .child(
                    PopoverClose::new("notification-close")
                        .accessibility_label("Close")
                        .child("Close"),
                ),
        )
}
