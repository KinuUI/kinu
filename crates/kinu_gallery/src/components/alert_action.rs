use crate::ui::alert::Alert;
use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct ActionAlertExample {
    restored: bool,
}
impl ActionAlertExample {
    pub fn new() -> Self {
        Self { restored: false }
    }
}
impl Render for ActionAlertExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let restore = cx.listener(|this, _, _, cx| {
            this.restored = true;
            cx.notify();
        });
        let mut alert = Alert::new("saved")
            .title(if self.restored {
                "Changes restored"
            } else {
                "Changes saved"
            })
            .description(if self.restored {
                "Your previous settings have been restored."
            } else {
                "Your settings have been updated successfully."
            });
        if !self.restored {
            alert = alert.action(
                Button::new("undo")
                    .variant(ButtonVariant::Tertiary)
                    .size(ButtonSize::Compact)
                    .label("Undo")
                    .on_click(restore),
            );
        }
        div().w_full().max_w(px(576.)).child(alert)
    }
}
