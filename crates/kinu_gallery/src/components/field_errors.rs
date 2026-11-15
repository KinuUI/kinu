use crate::ui::field::{FieldLayout, field, field_error, field_errors, field_label};
use crate::ui::input::Input;
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use kinu_ui::FieldErrorMatch;

pub struct FieldErrorsPreview {
    value: SharedString,
}
impl FieldErrorsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: "ada@anthropic".into(),
        }
    }
}
impl Render for FieldErrorsPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let control = Input::new("work-email", self.value.clone()).on_change(cx.listener(
            |this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            },
        ));
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(384.))
            .gap(px(16.))
            .child(
                field(
                    "work-email-field",
                    control,
                    FieldLayout::Vertical,
                    window,
                    cx,
                )
                .invalid(true)
                .label(field_label(
                    "Work email address",
                    FieldLayout::Vertical,
                    window,
                    cx,
                ))
                .error(
                    field_error(FieldErrorMatch::Always, window, cx)
                        .message("Enter a valid email address"),
                ),
            )
            .children(field_errors(
                "password-requirements",
                &["At least 8 characters".into(), "One number".into()],
                window,
                cx,
            ))
    }
}
