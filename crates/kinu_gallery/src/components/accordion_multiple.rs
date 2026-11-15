use crate::ui::accordion::{Accordion, AccordionItem, AccordionSelection};
use gpui::{Context, IntoElement, Render, Window, div};
use gpui::prelude::*;

pub struct MultipleAccordionPreview {
    selected: AccordionSelection<u8>,
}
impl MultipleAccordionPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            selected: AccordionSelection::Multiple(vec![0, 2]),
        }
    }
}
impl Render for MultipleAccordionPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Accordion::new("multiple-accordion", self.selected.clone())
            .grouped()
            .item(AccordionItem::new(
                "first-section",
                0,
                "First Section",
                div().child("Multiple items can be expanded at the same time."),
            ))
            .item(AccordionItem::new(
                "second-section",
                1,
                "Second Section",
                div().child("Click any trigger to expand or collapse independently."),
            ))
            .item(AccordionItem::new(
                "third-section",
                2,
                "Third Section",
                div().child("Each item operates independently in multiple mode."),
            ))
            .on_change(cx.listener(|this, value: &AccordionSelection<u8>, _, cx| {
                this.selected = value.clone();
                cx.notify();
            }))
    }
}
