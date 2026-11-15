use crate::ui::checkbox::Checkbox;
use crate::ui::field::{FieldLayout, choice_card, field_description, field_group, field_label};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, px};
use kinu_ui::CheckState;

pub struct FieldChoicePreview {
    kubernetes: CheckState,
    vm: CheckState,
}
impl FieldChoicePreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            kubernetes: CheckState::Checked,
            vm: CheckState::Unchecked,
        }
    }
}
impl Render for FieldChoicePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kubernetes = Checkbox::new("kubernetes", self.kubernetes).on_change(cx.listener(
            |this, value: &CheckState, _, cx| {
                this.kubernetes = *value;
                cx.notify();
            },
        ));
        let vm = Checkbox::new("vm", self.vm).on_change(cx.listener(
            |this, value: &CheckState, _, cx| {
                this.vm = *value;
                cx.notify();
            },
        ));
        field_group(cx)
            .max_w(px(384.))
            .child(
                choice_card("kubernetes-field", kubernetes, window, cx)
                    .label(field_label(
                        "Kubernetes",
                        FieldLayout::LeadingControl,
                        window,
                        cx,
                    ))
                    .description(field_description(
                        "Run GPU workloads on a K8s cluster.",
                        window,
                        cx,
                    )),
            )
            .child(
                choice_card("vm-field", vm, window, cx)
                    .label(field_label(
                        "Virtual machine",
                        FieldLayout::LeadingControl,
                        window,
                        cx,
                    ))
                    .description(field_description(
                        "Access a cluster to run GPU workloads.",
                        window,
                        cx,
                    )),
            )
    }
}
