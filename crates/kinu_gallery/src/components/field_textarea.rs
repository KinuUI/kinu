use crate::ui::field::{FieldLayout, field, field_description, field_label};
use crate::ui::textarea::Textarea;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct FieldTextareaPreview {
    value: SharedString,
}
impl FieldTextareaPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for FieldTextareaPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let control = Textarea::new("feedback", self.value.clone())
            .placeholder("What worked, what didn't?")
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }));
        field(
            "feedback-field",
            control,
            FieldLayout::Vertical,
            window,
            cx,
        )
        .label(field_label(
            "Feedback",
            FieldLayout::Vertical,
            window,
            cx,
        ))
        .description(field_description(
            "It grows with your text.",
            window,
            cx,
        ))
        .max_w(px(384.))
    }
}
