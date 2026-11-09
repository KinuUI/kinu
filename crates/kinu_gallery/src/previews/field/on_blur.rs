use gpui::{Context, Hsla, IntoElement, Oklcha, Render, SharedString, Window, prelude::*, px};
use kinu_ui::{
    ColorScheme, Field, FieldDescription, FieldError, FieldErrorMatch, FieldLabel,
    FieldValidationMode, Input,
};

pub struct BlurValidatedField {
    value: SharedString,
}
impl BlurValidatedField {
    pub fn new() -> Self {
        Self { value: "".into() }
    }
}
impl Render for BlurValidatedField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let placeholder: Hsla = Oklcha::new(if dark { 0.708 } else { 0.556 }, 0., 0., 1.).into();
        let muted: Hsla = Oklcha::new(if dark { 0.708 } else { 0.439 }, 0., 0., 1.).into();
        let error: Hsla = if dark {
            Oklcha::new(0.704, 0.191, 22.216, 1.)
        } else {
            Oklcha::new(0.505, 0.213, 27.518, 1.)
        }
        .into();
        Field::new(
            "name-field",
            Input::new("name", self.value.clone())
                .placeholder("Required")
                .placeholder_color(placeholder)
                .caret_color(foreground)
                .w_full()
                .h(px(32.))
                .px(px(8.))
                .border_1()
                .border_color(foreground)
                .rounded_none()
                .bg(background)
                .text_color(foreground)
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::NORMAL)
                .focus(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(foreground)
                })
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                })),
        )
        .label(
            FieldLabel::new("Name")
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(foreground),
        )
        .required("Please enter your name")
        .validation_mode(FieldValidationMode::OnBlur)
        .error(
            FieldError::new(FieldErrorMatch::ValueMissing)
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::NORMAL)
                .text_color(error),
        )
        .description(
            FieldDescription::new("Visible on your profile")
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::NORMAL)
                .text_color(muted),
        )
        .w_full()
        .max_w(px(256.))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(4.))
    }
}
