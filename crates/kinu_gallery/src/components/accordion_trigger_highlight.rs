use crate::ui::accordion::{Accordion, AccordionHighlight, AccordionItem, AccordionSelection};
use gpui::{Context, IntoElement, Render, Window, div};
use gpui::prelude::*;

pub struct TriggerHighlightAccordionPreview {
    selected: AccordionSelection<u8>,
}
impl TriggerHighlightAccordionPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            selected: AccordionSelection::Single(Some(0)),
        }
    }
}
impl Render for TriggerHighlightAccordionPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Accordion::new("trigger-highlight-accordion", self.selected.clone())
            .grouped()
            .highlight(AccordionHighlight::Trigger)
            .item(AccordionItem::new(
                "expanded-section",
                0,
                "Expanded, but not tinted",
                div().child("The panel reads as part of the page rather than a filled block."),
            ))
            .item(AccordionItem::new(
                "hover-section",
                1,
                "Hover any row",
                div().child("The fill follows your cursor instead of marking a state."),
            ))
            .on_change(cx.listener(|this, value: &AccordionSelection<u8>, _, cx| {
                this.selected = value.clone();
                cx.notify();
            }))
    }
}
