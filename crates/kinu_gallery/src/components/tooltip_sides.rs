use crate::ui::button::Button;
use crate::ui::tooltip::{PopupSide, Tooltip};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};

pub struct TooltipSidesPreview {
    open: [bool; 4],
}
impl TooltipSidesPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { open: [false; 4] }
    }
}
impl Render for TooltipSidesPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div().flex().gap(px(16.)).p(px(40.));
        for (index, side, label) in [
            (0, PopupSide::Top, "Top"),
            (1, PopupSide::Right, "Right"),
            (2, PopupSide::Bottom, "Bottom"),
            (3, PopupSide::Left, "Left"),
        ] {
            let view = cx.entity().downgrade();
            let trigger = Button::new(("side-trigger", index))
                .label(label)
                .into_primitive(window, cx);
            row = row.child(
                Tooltip::new(("side-tooltip", index), self.open[index], trigger, label)
                    .side(side)
                    .on_open_change(move |open, _, _, cx| {
                        if let Some(view) = view.upgrade() {
                            view.update(cx, |state, cx| {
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
