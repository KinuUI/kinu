use gpui::{Context, Hsla, IntoElement, Oklcha, Render, SharedString, Window, prelude::*, px};
use kinu_ui::{ColorScheme, Field, FieldLabel, Fieldset, FieldsetLegend, Input};

pub struct BasicFieldset {
    company: SharedString,
    tax_id: SharedString,
}
impl BasicFieldset {
    pub fn new() -> Self {
        Self {
            company: "".into(),
            tax_id: "".into(),
        }
    }
}
impl Render for BasicFieldset {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let placeholder_color: Hsla =
            Oklcha::new(if dark { 0.708 } else { 0.556 }, 0., 0., 1.).into();
        let input = |id: &'static str, value: SharedString, placeholder: &'static str| {
            Input::new(id, value)
                .placeholder(placeholder)
                .placeholder_color(placeholder_color)
                .w_full()
                .h(px(32.))
                .px(px(8.))
                .border_1()
                .border_color(foreground)
                .rounded_none()
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::NORMAL)
                .bg(background)
                .text_color(foreground)
                .caret_color(foreground)
                .focus(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(foreground)
                })
        };
        let field = |id: &'static str, label: &'static str, control: Input| {
            Field::new(id, control)
                .label(
                    FieldLabel::new(label)
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(foreground),
                )
                .w_full()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(4.))
        };
        Fieldset::new("billing-details")
            .legend(
                FieldsetLegend::new("Billing details")
                    .w_full()
                    .border_b_1()
                    .border_color(foreground)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .text_color(foreground),
            )
            .w_full()
            .max_w(px(256.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(field(
                "company-field",
                "Company",
                input("company", self.company.clone(), "Enter company name").on_change(
                    cx.listener(|this, value: &SharedString, _, cx| {
                        this.company = value.clone();
                        cx.notify();
                    }),
                ),
            ))
            .child(field(
                "tax-id-field",
                "Tax ID",
                input("tax-id", self.tax_id.clone(), "Enter fiscal number").on_change(cx.listener(
                    |this, value: &SharedString, _, cx| {
                        this.tax_id = value.clone();
                        cx.notify();
                    },
                )),
            ))
    }
}
