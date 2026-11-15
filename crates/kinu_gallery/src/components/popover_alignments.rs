use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::popover::Popover;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use kinu_ui::{PopoverPositioner, PopupAlign};

pub struct PopoverAlignmentsExample {
    start: bool,
    center: bool,
    end: bool,
}
impl PopoverAlignmentsExample {
    pub fn new() -> Self {
        Self {
            start: false,
            center: false,
            end: false,
        }
    }
}
impl Render for PopoverAlignmentsExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change_start = cx.listener(|this, open: &bool, _, cx| {
            this.start = *open;
            cx.notify();
        });
        let change_center = cx.listener(|this, open: &bool, _, cx| {
            this.center = *open;
            cx.notify();
        });
        let change_end = cx.listener(|this, open: &bool, _, cx| {
            this.end = *open;
            cx.notify();
        });
        div()
            .flex()
            .gap(px(24.))
            .child(
                Popover::new("start", self.start, trigger("Start"))
                    .positioner(
                        PopoverPositioner::new()
                            .align(PopupAlign::Start)
                            .side_offset(px(4.)),
                    )
                    .w(px(160.))
                    .child("Aligned to start")
                    .on_open_change(move |open, _, window, cx| change_start(&open, window, cx)),
            )
            .child(
                Popover::new("center", self.center, trigger("Center"))
                    .positioner(
                        PopoverPositioner::new()
                            .align(PopupAlign::Center)
                            .side_offset(px(4.)),
                    )
                    .w(px(160.))
                    .child("Aligned to center")
                    .on_open_change(move |open, _, window, cx| change_center(&open, window, cx)),
            )
            .child(
                Popover::new("end", self.end, trigger("End"))
                    .positioner(
                        PopoverPositioner::new()
                            .align(PopupAlign::End)
                            .side_offset(px(4.)),
                    )
                    .w(px(160.))
                    .child("Aligned to end")
                    .on_open_change(move |open, _, window, cx| change_end(&open, window, cx)),
            )
    }
}
fn trigger(label: &'static str) -> Button {
    Button::new(label)
        .variant(ButtonVariant::Outline)
        .size(ButtonSize::Sm)
        .accessibility_label(label)
        .child(label)
}
