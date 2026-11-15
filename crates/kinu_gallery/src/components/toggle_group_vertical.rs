use crate::ui::icon::{Icon, IconName};
use crate::ui::toggle::ToggleVariant;
use crate::ui::toggle_group::{ToggleGroup, ToggleGroupItem};
use gpui::{Context, IntoElement, Orientation, Render, Window, prelude::*};
use kinu_ui::Selection;

pub struct VerticalToggleGroupExample {
    selection: Selection<&'static str>,
}
impl VerticalToggleGroupExample {
    pub fn new() -> Self {
        Self {
            selection: Selection::Multiple(vec!["bold", "italic"]),
        }
    }
}
impl Render for VerticalToggleGroupExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut group = ToggleGroup::new("format", self.selection.clone())
            .accessibility_label("Text formatting")
            .variant(ToggleVariant::Default)
            .orientation(Orientation::Vertical)
            .spacing(1.)
            .on_change(
                cx.listener(|this, selection: &Selection<&'static str>, _, cx| {
                    this.selection = selection.clone();
                    cx.notify();
                }),
            );
        for (value, label, icon) in [
            ("bold", "Toggle bold", IconName::Bold),
            ("italic", "Toggle italic", IconName::Italic),
            ("underline", "Toggle underline", IconName::Underline),
        ] {
            group = group.item(
                ToggleGroupItem::new(value, value)
                    .icon_only(true)
                    .accessibility_label(label)
                    .child(Icon::new(icon).size(16.).flex_none()),
            );
        }
        group
    }
}
