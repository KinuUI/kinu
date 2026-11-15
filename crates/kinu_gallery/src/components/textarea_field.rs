use crate::ui::utils::presentation::{ThemeScheme, TextRole, ComponentTheme};
use crate::ui::textarea::Textarea;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};
use kinu_ui::{ColorScheme, Field, FieldDescription, FieldLabel};

pub struct TextareaFieldPreview {
    value: SharedString,
}
impl TextareaFieldPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for TextareaFieldPreview {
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
            "feedback-field",
            Textarea::new("message", self.value.clone())
                .placeholder("What worked, what didn't?")
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                })),
        )
        .label(FieldLabel::new("Feedback").text_color(gpui::Hsla::from(colors.muted_foreground)))
        .description(
            FieldDescription::new("It grows with your text.")
                .text_size(px(caption.size))
                .line_height(px(caption.line_height))
                .text_color(gpui::Hsla::from(colors.muted_foreground)),
        )
        .flex()
        .flex_col()
        .gap(px(4.))
        .w_full()
        .max_w(px(384.))
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(body.size))
        .line_height(px(body.line_height))
    }
}
