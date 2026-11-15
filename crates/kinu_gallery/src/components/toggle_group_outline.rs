use crate::ui::toggle::ToggleVariant;
use crate::ui::toggle_group::{ToggleGroup, ToggleGroupItem};
use gpui::{Context, IntoElement, Render, Window, prelude::*};
use kinu_ui::Selection;

pub struct OutlineToggleGroupExample {
    selection: Selection<&'static str>,
}
impl OutlineToggleGroupExample {
    pub fn new() -> Self {
        Self {
            selection: Selection::Single(Some("all")),
        }
    }
}
impl Render for OutlineToggleGroupExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ToggleGroup::new("calls", self.selection.clone())
            .accessibility_label("Call filter")
            .variant(ToggleVariant::Outline)
            .item(
                ToggleGroupItem::new("all", "all")
                    .accessibility_label("Toggle all")
                    .child("All"),
            )
            .item(
                ToggleGroupItem::new("missed", "missed")
                    .accessibility_label("Toggle missed")
                    .child("Missed"),
            )
            .on_change(
                cx.listener(|this, selection: &Selection<&'static str>, _, cx| {
                    this.selection = selection.clone();
                    cx.notify();
                }),
            )
    }
}
