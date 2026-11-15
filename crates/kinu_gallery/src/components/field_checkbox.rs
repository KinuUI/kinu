use crate::ui::checkbox::Checkbox;
use crate::ui::field::{
    FieldLayout,
    LegendVariant,
    field,
    field_description,
    field_group,
    field_label,
    fieldset,
    fieldset_legend,
};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, px};
use kinu_ui::CheckState;

pub struct FieldCheckboxPreview {
    replies: CheckState,
    mentions: CheckState,
}
impl FieldCheckboxPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            replies: CheckState::Checked,
            mentions: CheckState::Unchecked,
        }
    }
}
impl Render for FieldCheckboxPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let replies = Checkbox::new("replies", self.replies).on_change(cx.listener(
            |this, value: &CheckState, _, cx| {
                this.replies = *value;
                cx.notify();
            },
        ));
        let mentions = Checkbox::new("mentions", self.mentions).on_change(cx.listener(
            |this, value: &CheckState, _, cx| {
                this.mentions = *value;
                cx.notify();
            },
        ));
        fieldset("notifications", cx)
            .w_full()
            .max_w(px(384.))
            .legend(fieldset_legend(
                "Notify me about",
                LegendVariant::Label,
                window,
                cx,
            ))
            .child(
                field_group(cx)
                    .child(
                        field(
                            "replies-field",
                            replies,
                            FieldLayout::LeadingControl,
                            window,
                            cx,
                        )
                        .label(field_label(
                            "Replies to my comments",
                            FieldLayout::LeadingControl,
                            window,
                            cx,
                        )),
                    )
                    .child(
                        field(
                            "mentions-field",
                            mentions,
                            FieldLayout::LeadingControl,
                            window,
                            cx,
                        )
                        .label(field_label(
                            "Mentions",
                            FieldLayout::LeadingControl,
                            window,
                            cx,
                        ))
                        .description(field_description(
                            "Only from people in your workspace.",
                            window,
                            cx,
                        )),
                    ),
            )
    }
}
