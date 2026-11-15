use crate::ui::input_otp::InputOtp;
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    InputOtp::new("verification-code", "", 6).accessibility_label("Verification code")
}
