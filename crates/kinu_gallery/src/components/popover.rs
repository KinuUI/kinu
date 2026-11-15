use crate::ui::button::{Button, ButtonVariant};
use crate::ui::popover::Popover;
use gpui::{Context, IntoElement, Render, Window, prelude::*, px};
use kinu_ui::{PopoverPositioner, PopupAlign};

pub struct BasicPopoverExample {
    open: bool,
}
impl BasicPopoverExample {
    pub fn new() -> Self {
        Self { open: false }
    }
}
impl Render for BasicPopoverExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trigger = Button::new("open-popover")
            .variant(ButtonVariant::Outline)
            .accessibility_label("Open Popover")
            .child("Open Popover");
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        Popover::new("dimensions", self.open, trigger)
            .positioner(
                PopoverPositioner::new()
                    .align(PopupAlign::Start)
                    .side_offset(px(4.)),
            )
            .title("Dimensions")
            .description("Set the dimensions for the layer.")
            .on_open_change(move |open, _, window, cx| change(&open, window, cx))
    }
}
