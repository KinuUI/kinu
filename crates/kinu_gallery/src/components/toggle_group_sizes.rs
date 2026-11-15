use crate::ui::toggle::{ToggleSize, ToggleVariant};
use crate::ui::toggle_group::{ToggleGroup, ToggleGroupItem};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use kinu_ui::Selection;

pub struct ToggleGroupSizesExample {
    small: Selection<&'static str>,
    default: Selection<&'static str>,
}
impl ToggleGroupSizesExample {
    pub fn new() -> Self {
        Self {
            small: Selection::Single(Some("top")),
            default: Selection::Single(Some("top")),
        }
    }
}
impl Render for ToggleGroupSizesExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                directions("small", self.small.clone(), ToggleSize::Sm).on_change(cx.listener(
                    |this, selection: &Selection<&'static str>, _, cx| {
                        this.small = selection.clone();
                        cx.notify();
                    },
                )),
            )
            .child(
                directions("default", self.default.clone(), ToggleSize::Default).on_change(
                    cx.listener(|this, selection: &Selection<&'static str>, _, cx| {
                        this.default = selection.clone();
                        cx.notify();
                    }),
                ),
            )
    }
}
fn directions(
    id: &'static str,
    selection: Selection<&'static str>,
    size: ToggleSize,
) -> ToggleGroup<&'static str> {
    let mut group = ToggleGroup::new(id, selection)
        .variant(ToggleVariant::Outline)
        .size(size)
        .accessibility_label("Directions");
    for (value, label) in [
        ("top", "Top"),
        ("bottom", "Bottom"),
        ("left", "Left"),
        ("right", "Right"),
    ] {
        group = group.item(
            ToggleGroupItem::new(value, value)
                .accessibility_label(format!("Toggle {value}"))
                .child(label),
        );
    }
    group
}
