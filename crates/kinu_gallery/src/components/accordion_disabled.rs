use crate::ui::accordion::{Accordion, AccordionItem, AccordionSelection};
use gpui::{Context, IntoElement, Render, Window, div};
use gpui::prelude::*;

pub struct DisabledAccordionPreview {
    selected: AccordionSelection<u8>,
}
impl DisabledAccordionPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            selected: AccordionSelection::Single(Some(0)),
        }
    }
}
impl Render for DisabledAccordionPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Accordion::new("disabled-item-accordion", self.selected.clone())
            .grouped()
            .item(AccordionItem::new(
                "available-section",
                0,
                "Available Section",
                div().child("This section can be opened and closed."),
            ))
            .item(
                AccordionItem::new(
                    "unavailable-section",
                    1,
                    "Unavailable Section",
                    div().child("This section is unavailable."),
                )
                .disabled(true),
            )
            .on_change(cx.listener(|this, value: &AccordionSelection<u8>, _, cx| {
                this.selected = value.clone();
                cx.notify();
            }))
    }
}
