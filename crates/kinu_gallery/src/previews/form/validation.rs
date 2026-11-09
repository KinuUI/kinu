use gpui::{Context, Hsla, IntoElement, Oklcha, Render, SharedString, Window, prelude::*, px};
use kinu_ui::{
    Button, ButtonType, ColorScheme, Field, FieldError, FieldErrorMatch, FieldLabel, Form,
    FormActions, FormError, FormErrors, FormSubmission, FormValue, Input,
};

pub struct ValidatedForm {
    name: SharedString,
    age: SharedString,
    errors: FormErrors,
    actions: FormActions,
}
impl ValidatedForm {
    pub fn new() -> Self {
        Self {
            name: "".into(),
            age: "".into(),
            errors: FormErrors::default(),
            actions: FormActions::new(),
        }
    }
}
impl Render for ValidatedForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = FormColors::new(window, cx);
        let name = text_field(
            "name-field",
            "name",
            "Name",
            "Enter name",
            self.name.clone(),
            cx.listener(|this, value: &SharedString, _, cx| {
                this.name = value.clone();
                cx.notify();
            }),
            colors,
        );
        let age = text_field(
            "age-field",
            "age",
            "Age",
            "Enter age",
            self.age.clone(),
            cx.listener(|this, value: &SharedString, _, cx| {
                this.age = value.clone();
                cx.notify();
            }),
            colors,
        );
        Form::new("profile")
            .accessibility_label("Profile")
            .actions(&self.actions)
            .errors(&self.errors)
            .w_full()
            .max_w(px(256.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(name)
            .child(age)
            .child(
                Button::new("submit")
                    .button_type(ButtonType::Submit)
                    .accessibility_label("Submit")
                    .w_full()
                    .h(px(32.))
                    .px(px(12.))
                    .gap(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(colors.foreground)
                    .rounded_none()
                    .bg(colors.background)
                    .text_color(colors.foreground)
                    .text_size(px(14.))
                    .line_height(gpui::relative(1.))
                    .font_weight(gpui::FontWeight::NORMAL)
                    .whitespace_nowrap()
                    .hover(move |style| style.bg(colors.hover))
                    .active(move |style| style.bg(colors.active))
                    .focus_visible(move |style| {
                        style
                            .outline_width(px(2.))
                            .outline_offset(px(-1.))
                            .outline_color(colors.foreground)
                    })
                    .child("Submit"),
            )
            .on_submit(cx.listener(|this, submission: &FormSubmission, _, cx| {
                let name = submission
                    .values
                    .get("name")
                    .and_then(FormValue::as_text)
                    .expect("Profile form requires a text name field");
                let age = submission
                    .values
                    .get("age")
                    .and_then(FormValue::as_text)
                    .expect("Profile form requires a text age field");
                this.errors = FormErrors::new(validate_profile(name, age));
                cx.notify();
            }))
    }
}

#[derive(Clone, Copy)]
struct FormColors {
    foreground: Hsla,
    background: Hsla,
    placeholder: Hsla,
    error: Hsla,
    hover: Hsla,
    active: Hsla,
}
impl FormColors {
    fn new(window: &Window, cx: &gpui::App) -> Self {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        Self {
            foreground: Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into(),
            background: Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into(),
            placeholder: Oklcha::new(if dark { 0.708 } else { 0.556 }, 0., 0., 1.).into(),
            error: if dark {
                Oklcha::new(0.704, 0.191, 22.216, 1.)
            } else {
                Oklcha::new(0.505, 0.213, 27.518, 1.)
            }
            .into(),
            hover: Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into(),
            active: Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into(),
        }
    }
}
fn text_field(
    id: &'static str,
    name: &'static str,
    label: &'static str,
    placeholder: &'static str,
    value: SharedString,
    change: impl Fn(&SharedString, &mut Window, &mut gpui::App) + 'static,
    colors: FormColors,
) -> Field<Input> {
    Field::new(
        id,
        Input::new(name, value)
            .placeholder(placeholder)
            .placeholder_color(colors.placeholder)
            .caret_color(colors.foreground)
            .w_full()
            .h(px(32.))
            .px(px(8.))
            .border_1()
            .border_color(colors.foreground)
            .rounded_none()
            .bg(colors.background)
            .text_color(colors.foreground)
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .focus(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(-1.))
                    .outline_color(colors.foreground)
            })
            .on_change(change),
    )
    .name(name)
    .label(
        FieldLabel::new(label)
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(colors.foreground),
    )
    .error(
        FieldError::new(FieldErrorMatch::Invalid)
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(colors.error),
    )
    .w_full()
    .flex()
    .flex_col()
    .items_start()
    .gap(px(4.))
}
fn validate_profile(name: &str, age: &str) -> Vec<FormError> {
    let mut errors = Vec::new();
    if name.is_empty() {
        errors.push(FormError::new("name", "Name is required"));
    }
    let age = age.trim();
    if age.is_empty() {
        errors.push(FormError::new("age", "Age must be a positive number"));
    } else {
        match age.parse::<f64>() {
            Ok(value) if value.is_finite() && value > 0. => {}
            Ok(value) if value.is_finite() => {
                errors.push(FormError::new("age", "Age must be a positive number"))
            }
            _ => errors.push(FormError::new("age", "Age must be a number")),
        }
    }
    errors
}
