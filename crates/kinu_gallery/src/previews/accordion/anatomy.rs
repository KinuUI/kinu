use gpui::{IntoElement, prelude::*};
use kinu_ui::{
    Accordion, AccordionItem, AccordionSelection, Button, CollapsiblePanel, PanelRetention,
};

pub fn anatomy() -> impl IntoElement {
    Accordion::new("faq", AccordionSelection::Single(None)).item(AccordionItem::new(
        "introduction",
        0u8,
        Button::new("introduction-trigger").child("What is Kinu UI?"),
        CollapsiblePanel::new(PanelRetention::KeepMounted)
            .child("Unstyled controls for native Rust applications."),
    ))
}
