use crate::ui::button::{Button, ButtonVariant};
use crate::ui::sheet::{PopupActions, Sheet, SheetSide};
use gpui::{Context, IntoElement, Render, StyleRefinement, Window, div, prelude::*, px, relative};

pub struct SidesSheetExample {
    selected: Option<SheetSide>,
}
impl SidesSheetExample {
    pub fn new() -> Self {
        Self { selected: None }
    }
}
impl Render for SidesSheetExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().flex().flex_wrap().gap(px(8.));
        for (side, label) in [
            (SheetSide::Top, "Top"),
            (SheetSide::Right, "Right"),
            (SheetSide::Bottom, "Bottom"),
            (SheetSide::Left, "Left"),
        ] {
            let actions = PopupActions::new();
            let close = actions.clone();
            let change = cx.listener(move |this, open: &bool, _, cx| {
                this.selected = if *open { Some(side) } else { None };
                cx.notify();
            });
            let mut scroll = div()
                .id(("sheet-scroll", side as usize))
                .min_h(px(0.))
                .flex_1()
                .overflow_y_scroll()
                .px(px(16.));
            for _ in 0..10 {
                scroll=scroll.child(div().mb(px(8.)).line_height(relative(1.625)).child("Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur. Excepteur sint occaecat cupidatat non proident, sunt in culpa qui officia deserunt mollit anim id est laborum."));
            }
            let mut sheet = Sheet::new(
                ("side-sheet", side as usize),
                self.selected == Some(side),
                "Edit profile",
            )
            .side(side)
            .actions(actions)
            .trigger(
                Button::new(("side-trigger", side as usize))
                    .variant(ButtonVariant::Outline)
                    .label(label),
            )
            .description("Make changes to your profile here. Click save when you're done.")
            .child(scroll)
            .footer(
                Button::new(("side-save", side as usize))
                    .label("Save changes")
                    .button_type(kinu_ui::ButtonType::Submit),
            )
            .footer(
                Button::new(("side-close", side as usize))
                    .variant(ButtonVariant::Outline)
                    .label("Cancel")
                    .on_click(move |_, window, cx| {
                        close.close(window, cx).expect("mounted sheet close action")
                    }),
            )
            .on_open_change(move |open, _, window, cx| change(&open, window, cx));
            if matches!(side, SheetSide::Top | SheetSide::Bottom) {
                sheet = sheet.content_style(
                    StyleRefinement::default().max_h(window.viewport_size().height * 0.5),
                );
            }
            root = root.child(sheet);
        }
        root
    }
}
