use crate::ui::input_otp::InputOtp;
use gpui::{Context, Render, SharedString, Window, prelude::*};

pub struct DisabledInputOtpExample {
    value: SharedString,
}
impl DisabledInputOtpExample {
    pub fn new() -> Self {
        Self {
            value: "123456".into(),
        }
    }
}
impl Render for DisabledInputOtpExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        InputOtp::new("verification-code", self.value.clone(), 6)
            .accessibility_label("Verification code")
            .disabled(true)
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }))
    }
}
