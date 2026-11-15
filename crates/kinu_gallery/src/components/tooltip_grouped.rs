use crate::ui::button::Button;
use crate::ui::tooltip::{Tooltip, TooltipGroup};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use std::time::Duration;

pub struct TooltipGroupedPreview {
    open: [bool; 3],
}
impl TooltipGroupedPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { open: [false; 3] }
    }
}
impl Render for TooltipGroupedPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let group = TooltipGroup::new("formatting", Duration::from_millis(300), window, cx);
        let mut row = div().flex().gap(px(8.)).p(px(24.));
        for (index, label, description) in [
            (0, "Bold", "Make text bold"),
            (1, "Italic", "Make text italic"),
            (2, "Underline", "Underline text"),
        ] {
            let owner = cx.entity().downgrade();
            let trigger = Button::new(("formatting-trigger", index))
                .label(label)
                .into_primitive(window, cx);
            row = row.child(
                Tooltip::new(
                    ("formatting-tooltip", index),
                    self.open[index],
                    trigger,
                    description,
                )
                .group(&group)
                .on_open_change(move |open, _, _, cx| {
                    if let Some(owner) = owner.upgrade() {
                        owner.update(cx, |state, cx| {
                            state.open[index] = open;
                            cx.notify();
                        });
                    }
                }),
            );
        }
        row
    }
}
