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
use crate::ui::input::Input;
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};

pub struct FieldFieldsetPreview {
    street: SharedString,
    city: SharedString,
    zip: SharedString,
}
impl FieldFieldsetPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            street: "".into(),
            city: "".into(),
            zip: "".into(),
        }
    }
}
impl Render for FieldFieldsetPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let street = Input::new("street", self.street.clone())
            .placeholder("123 Main St")
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.street = value.clone();
                cx.notify();
            }));
        let city = Input::new("city", self.city.clone())
            .placeholder("Paris")
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.city = value.clone();
                cx.notify();
            }));
        let zip = Input::new("zip", self.zip.clone())
            .placeholder("75001")
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.zip = value.clone();
                cx.notify();
            }));
        fieldset("address", cx)
            .w_full()
            .max_w(px(384.))
            .legend(fieldset_legend(
                "Address",
                LegendVariant::Legend,
                window,
                cx,
            ))
            .child(field_description(
                "We need your address to deliver your order.",
                window,
                cx,
            ))
            .child(
                field_group(cx)
                    .child(
                        field(
                            "street-field",
                            street,
                            FieldLayout::Vertical,
                            window,
                            cx,
                        )
                        .label(field_label(
                            "Street address",
                            FieldLayout::Vertical,
                            window,
                            cx,
                        )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(16.))
                            .child(
                                field(
                                    "city-field",
                                    city,
                                    FieldLayout::Vertical,
                                    window,
                                    cx,
                                )
                                .label(field_label(
                                    "City",
                                    FieldLayout::Vertical,
                                    window,
                                    cx,
                                ))
                                .flex_1()
                                .min_w_0(),
                            )
                            .child(
                                field(
                                    "zip-field",
                                    zip,
                                    FieldLayout::Vertical,
                                    window,
                                    cx,
                                )
                                .label(field_label(
                                    "Postal code",
                                    FieldLayout::Vertical,
                                    window,
                                    cx,
                                ))
                                .flex_1()
                                .min_w_0(),
                            ),
                    ),
            )
    }
}
