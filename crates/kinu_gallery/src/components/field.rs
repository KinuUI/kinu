use crate::ui::field::{FieldLayout, field, field_description, field_label};
use crate::ui::input::Input;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct FieldPreview {
    value: SharedString,
}
impl FieldPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for FieldPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let control = Input::new("username", self.value.clone())
            .placeholder("ada")
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }));
        field(
            "username-field",
            control,
            FieldLayout::Vertical,
            window,
            cx,
        )
        .label(field_label(
            "Username",
            FieldLayout::Vertical,
            window,
            cx,
        ))
        .description(field_description(
            "Choose a unique username for your account.",
            window,
            cx,
        ))
        .max_w(px(384.))
    }
}
