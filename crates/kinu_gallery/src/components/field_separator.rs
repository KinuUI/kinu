use crate::ui::button::{Button, ButtonVariant};
use crate::ui::field::{FieldLayout, field, field_group, field_label, field_separator};
use crate::ui::input::Input;
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, px};

pub struct FieldSeparatorPreview {
    value: SharedString,
}
impl FieldSeparatorPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for FieldSeparatorPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let control = Input::new("sso-email", self.value.clone())
            .placeholder("you@company.com")
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }));
        field_group(cx)
            .max_w(px(384.))
            .child(
                field(
                    "sso-field",
                    control,
                    FieldLayout::Vertical,
                    window,
                    cx,
                )
                .label(field_label(
                    "Work email",
                    FieldLayout::Vertical,
                    window,
                    cx,
                )),
            )
            .child(field_separator(
                Some("Or continue with".into()),
                window,
                cx,
            ))
            .child(
                Button::new("continue-sso")
                    .variant(ButtonVariant::Secondary)
                    .child("Continue with SSO")
                    .w_full(),
            )
    }
}
