use crate::ui::accordion::{Accordion, AccordionItem, AccordionSelection};
use gpui::{Context, IntoElement, Render, Window, div};
use gpui::prelude::*;

pub struct AccordionPreview {
    selected: AccordionSelection<u8>,
}
impl AccordionPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            selected: AccordionSelection::Single(Some(0)),
        }
    }
}
impl Render for AccordionPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Accordion::new("standalone-accordion", self.selected.clone())
            .item(AccordionItem::new("introduction", 0, "What is this component?", div().child("A collapsible accordion with animated expand/collapse and spring-animated chevron.")))
            .on_change(cx.listener(|this, value: &AccordionSelection<u8>, _, cx| { this.selected = value.clone(); cx.notify(); }))
    }
}
