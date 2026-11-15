use crate::ui::button::Button;
use crate::ui::tooltip::{PopupSide, Tooltip, TooltipCursorAxis};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};

pub struct TooltipFollowCursorPreview {
    open: [bool; 2],
}
impl TooltipFollowCursorPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { open: [false; 2] }
    }
}
impl Render for TooltipFollowCursorPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let horizontal_owner = cx.entity().downgrade();
        let vertical_owner = cx.entity().downgrade();
        let horizontal = Button::new("horizontal-trigger")
            .label("Move across this trigger")
            .w(px(260.))
            .into_primitive(window, cx);
        let vertical = Button::new("vertical-trigger")
            .label("Move vertically")
            .h(px(140.))
            .into_primitive(window, cx);
        div()
            .flex()
            .items_center()
            .gap(px(32.))
            .p(px(40.))
            .child(
                Tooltip::new(
                    "horizontal-tooltip",
                    self.open[0],
                    horizontal,
                    "Follows the pointer horizontally",
                )
                .follow_cursor(TooltipCursorAxis::Horizontal)
                .on_open_change(move |open, _, _, cx| {
                    if let Some(owner) = horizontal_owner.upgrade() {
                        owner.update(cx, |state, cx| {
                            state.open[0] = open;
                            cx.notify();
                        });
                    }
                }),
            )
            .child(
                Tooltip::new(
                    "vertical-tooltip",
                    self.open[1],
                    vertical,
                    "Follows the pointer vertically",
                )
                .side(PopupSide::Right)
                .follow_cursor(TooltipCursorAxis::Vertical)
                .on_open_change(move |open, _, _, cx| {
                    if let Some(owner) = vertical_owner.upgrade() {
                        owner.update(cx, |state, cx| {
                            state.open[1] = open;
                            cx.notify();
                        });
                    }
                }),
            )
    }
}
