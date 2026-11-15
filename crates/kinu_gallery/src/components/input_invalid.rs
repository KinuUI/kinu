use crate::ui::utils::presentation::{ThemeScheme, TextRole, ComponentTheme};
use crate::ui::input::Input;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};
use kinu_ui::{ColorScheme, Field, FieldError, FieldErrorMatch, FieldLabel};

pub struct InputInvalidPreview {
    value: SharedString,
}
impl InputInvalidPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: "ada@anthropic".into(),
        }
    }
}
impl Render for InputInvalidPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let body = TextRole::Body.metrics(tokens.size, &tokens);
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        Field::new(
            "email-field",
            Input::new("email", self.value.clone())
                .invalid(true)
                .placeholder("")
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                })),
        )
        .label(FieldLabel::new("Work email address").text_color(gpui::Hsla::from(colors.destructive)))
        .invalid(true)
        .error(
            FieldError::new(FieldErrorMatch::Always)
                .message("Enter a valid email address")
                .text_size(px(caption.size))
                .line_height(px(caption.line_height))
                .text_color(gpui::Hsla::from(colors.destructive)),
        )
        .flex()
        .flex_col()
        .gap(px(4.))
        .w_full()
        .max_w(px(320.))
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(body.size))
        .line_height(px(body.line_height))
    }
}
