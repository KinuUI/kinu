use crate::ui::button::{Button, ButtonVariant};
use crate::ui::input::Input;
use crate::ui::label::{LabelUsage, label};
use crate::ui::sheet::{PopupActions, Sheet};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use kinu_ui::Field;

pub struct BasicSheetExample {
    open: bool,
    name: gpui::SharedString,
    username: gpui::SharedString,
}
impl BasicSheetExample {
    pub fn new() -> Self {
        Self {
            open: false,
            name: "Pedro Duarte".into(),
            username: "@peduarte".into(),
        }
    }
}
impl Render for BasicSheetExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actions = PopupActions::new();
        let close = actions.clone();
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let fields = div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(24.))
            .px(px(16.))
            .child(
                Field::new(
                    "sheet-name-field",
                    Input::new("sheet-demo-name", self.name.clone()).on_change(cx.listener(
                        |this, value: &gpui::SharedString, _, cx| {
                            this.name = value.clone();
                            cx.notify();
                        },
                    )),
                )
                .label(label("Name", LabelUsage::Default, false, window, cx))
                .flex()
                .flex_col()
                .gap(px(12.)),
            )
            .child(
                Field::new(
                    "sheet-username-field",
                    Input::new("sheet-demo-username", self.username.clone()).on_change(
                        cx.listener(|this, value: &gpui::SharedString, _, cx| {
                            this.username = value.clone();
                            cx.notify();
                        }),
                    ),
                )
                .label(label("Username", LabelUsage::Default, false, window, cx))
                .flex()
                .flex_col()
                .gap(px(12.)),
            );
        Sheet::new("profile-sheet", self.open, "Edit profile")
            .trigger(
                Button::new("sheet-trigger")
                    .variant(ButtonVariant::Outline)
                    .label("Open"),
            )
            .description("Make changes to your profile here. Click save when you're done.")
            .actions(actions)
            .child(fields)
            .footer(
                Button::new("sheet-save")
                    .label("Save changes")
                    .button_type(kinu_ui::ButtonType::Submit),
            )
            .footer(
                Button::new("sheet-close")
                    .variant(ButtonVariant::Outline)
                    .label("Close")
                    .on_click(move |_, window, cx| {
                        close.close(window, cx).expect("mounted sheet close action")
                    }),
            )
            .on_open_change(move |open, _, window, cx| change(&open, window, cx))
    }
}
