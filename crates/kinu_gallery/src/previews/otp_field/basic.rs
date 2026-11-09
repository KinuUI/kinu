use gpui::{
    Context, FontWeight, Hsla, IntoElement, Oklcha, Render, SharedString, Window, prelude::*, px,
};
use kinu_ui::{ColorScheme, Field, FieldDescription, FieldLabel, OtpField};

pub struct BasicOtpField {
    value: SharedString,
}
impl BasicOtpField {
    pub fn new() -> Self {
        Self { value: "".into() }
    }
}
impl Render for BasicOtpField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let paper: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let muted: Hsla = Oklcha::new(if dark { 0.708 } else { 0.439 }, 0., 0., 1.).into();
        Field::new(
            "verification-code-field",
            OtpField::new("verification-code", self.value.clone(), 6)
                .flex()
                .gap(px(8.))
                .w_full()
                .slot_style(move |style| {
                    style
                        .size(px(40.))
                        .p(px(0.))
                        .border_1()
                        .border_color(ink)
                        .rounded_none()
                        .bg(paper)
                        .text_color(ink)
                        .font_family(".SystemUIFont")
                        .text_size(px(16.))
                        .line_height(px(24.))
                        .font_weight(FontWeight::NORMAL)
                        .text_center()
                })
                .slot_focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(ink)
                })
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                })),
        )
        .label(
            FieldLabel::new("Verification code")
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(ink),
        )
        .description(
            FieldDescription::new("Enter the 6-character code we sent to your device.")
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(FontWeight::NORMAL)
                .text_color(muted),
        )
        .flex()
        .flex_col()
        .items_start()
        .gap(px(4.))
        .w_full()
        .max_w(px(320.))
    }
}
