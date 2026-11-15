use crate::ui::alert_dialog::{AlertDialog, PopupActions};
use crate::ui::button::{Button, ButtonVariant};
use gpui::{Context, IntoElement, Render, Window};

pub struct BasicAlertDialogExample {
    open: bool,
    actions: PopupActions,
}
impl BasicAlertDialogExample {
    pub fn new() -> Self {
        Self {
            open: false,
            actions: PopupActions::new(),
        }
    }
}
impl Render for BasicAlertDialogExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        let cancel = self.actions.clone();
        AlertDialog::new("delete-account", self.open, "Are you absolutely sure?")
            .trigger(Button::new("show-alert").variant(ButtonVariant::Outline).label("Show Dialog"))
            .description("This action cannot be undone. This will permanently delete your account and remove your data from our servers.")
            .actions(self.actions.clone())
            .footer(Button::new("cancel").variant(ButtonVariant::Outline).label("Cancel").on_click(move |_, window, cx| { cancel.close(window, cx).expect("mounted alert action"); }))
            .footer(Button::new("continue").label("Continue"))
            .on_open_change(move |open, _, _, cx| { if let Some(owner) = owner.upgrade() { owner.update(cx, |view, cx| { view.open = open; cx.notify(); }); } })
    }
}
