use crate::ui::accordion::{Accordion, AccordionItem, AccordionSelection};
use gpui::{Context, IntoElement, Render, Window, div};
use gpui::prelude::*;

pub struct AccordionAnatomy {
    selected: AccordionSelection<u8>,
}

pub fn anatomy(_: &mut Context<AccordionAnatomy>) -> AccordionAnatomy {
    AccordionAnatomy {
        selected: AccordionSelection::Single(None),
    }
}

impl Render for AccordionAnatomy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Accordion::new("accordion", self.selected.clone())
            .item(AccordionItem::new(
                "section",
                0,
                "Section title",
                div().child("Section content"),
            ))
            .on_change(
                cx.listener(|this, selected: &AccordionSelection<u8>, _, cx| {
                    this.selected = selected.clone();
                    cx.notify();
                }),
            )
    }
}
