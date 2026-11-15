use crate::ui::accordion::{Accordion, AccordionItem, AccordionSelection};
use gpui::{Context, IntoElement, Render, Window, div};
use gpui::prelude::*;

pub struct GroupedAccordionPreview {
    selected: AccordionSelection<u8>,
}
impl GroupedAccordionPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            selected: AccordionSelection::Single(Some(0)),
        }
    }
}
impl Render for GroupedAccordionPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Accordion::new("grouped-accordion", self.selected.clone()).grouped()
            .item(AccordionItem::new("getting-started", 0, "Getting Started", div().child("Install the component and import it into your project. The accordion supports both single and multiple expand modes.")))
            .item(AccordionItem::new("styling", 1, "Styling", div().child("The component integrates with the shape system for rounded, pill or sharp border-radius variants. All animations use spring physics.")))
            .item(AccordionItem::new("accessibility", 2, "Accessibility", div().child("Use the keyboard to open and close sections. Focus returns to the heading when a section containing the focused control closes.")))
            .item(AccordionItem::new("animation", 3, "Animation", div().child("Smooth height transitions and spring-animated chevron rotation. The fluid hover background tracks your cursor.")))
            .on_change(cx.listener(|this, value: &AccordionSelection<u8>, _, cx| { this.selected = value.clone(); cx.notify(); }))
    }
}
