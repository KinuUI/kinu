use crate::ui::button::Button;
use crate::ui::tooltip::Tooltip;
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};

pub struct FlowTooltipAnatomy {
    open: bool,
}
impl FlowTooltipAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { open: false }
    }
}
impl Render for FlowTooltipAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let trigger = Button::new("tooltip-trigger")
            .label("Hover or focus")
            .into_primitive(window, cx);
        div().p(px(24.)).child(
            Tooltip::new("tooltip", self.open, trigger, "Save changes").on_open_change(
                move |open, _, _, cx| {
                    if let Some(view) = view.upgrade() {
                        view.update(cx, |state, cx| {
                            state.open = open;
                            cx.notify();
                        });
                    }
                },
            ),
        )
    }
}
