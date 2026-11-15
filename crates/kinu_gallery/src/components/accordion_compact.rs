use crate::ui::accordion::{Accordion, AccordionItem, AccordionSelection};
use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use gpui::{Context, IntoElement, Render, Window, div};
use gpui::prelude::*;

pub struct CompactAccordionPreview {
    selected: AccordionSelection<u8>,
}
impl CompactAccordionPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            selected: AccordionSelection::Single(Some(0)),
        }
    }
}
impl Render for CompactAccordionPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        Accordion::new("compact-accordion", self.selected.clone())
            .grouped()
            .tokens(tokens.clone())
            .item(AccordionItem::new(
                "compact-first",
                0,
                "First Section",
                div().child(
                    "The compact size reduces the heading, indicator, and spacing together.",
                ),
            ))
            .item(AccordionItem::new(
                "compact-second",
                1,
                "Second Section",
                div().child("Each item remains independently controlled."),
            ))
            .on_change(cx.listener(|this, value: &AccordionSelection<u8>, _, cx| {
                this.selected = value.clone();
                cx.notify();
            }))
    }
}
