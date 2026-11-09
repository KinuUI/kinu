use gpui::{
    Context, FontFeatures, FontWeight, Hsla, IntoElement, Oklcha, Render, Window, prelude::*, px,
    svg,
};
use kinu_ui::{
    ColorScheme, NumberField, NumberFieldChange, NumberFieldGroup, NumberFieldInput,
    NumberFieldScrubArea, NumberFieldStepper,
};
use std::sync::Arc;

const PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"><path d="M1.5 8h13M8 14.5v-13"/></svg>"##;
const MINUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"><path d="M1.5 8h13"/></svg>"##;

pub struct BasicNumberField {
    value: Option<f64>,
}
impl BasicNumberField {
    pub fn new() -> Self {
        Self { value: Some(100.) }
    }
}
impl Render for BasicNumberField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let colors = Colors {
            foreground: Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into(),
            background: Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into(),
            hover: Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into(),
            active: Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into(),
            disabled: Oklcha::new(if dark { 0.708 } else { 0.556 }, 0., 0., 1.).into(),
        };
        let mut input_font = window.text_style().font();
        input_font.weight = FontWeight::NORMAL;
        input_font.features = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let font_id = window.text_system().resolve_font(&input_font);
        let input_width = window
            .text_system()
            .ch_advance(font_id, px(14.))
            .expect("Number field input font must provide the advance width of zero")
            * 7.;
        let foreground = colors.foreground;
        NumberField::new("amount", self.value)
            .accessibility_label("Amount")
            .group(NumberFieldGroup::new().flex().h(px(32.)))
            .input(
                NumberFieldInput::new()
                    .w(input_width)
                    .h_full()
                    .px(px(8.))
                    .border_1()
                    .border_color(colors.foreground)
                    .rounded_none()
                    .bg(colors.background)
                    .text_color(colors.foreground)
                    .font(input_font)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_left()
                    .focus(move |style| {
                        style
                            .outline_width(px(2.))
                            .outline_offset(px(-1.))
                            .outline_color(foreground)
                    }),
            )
            .decrement(stepper("Decrease amount", MINUS, &colors).border_r_0())
            .increment(stepper("Increase amount", PLUS, &colors).border_l_0())
            .scrub_area(
                NumberFieldScrubArea::new()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(colors.foreground)
                    .child("Amount"),
            )
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .on_change(cx.listener(|this, change: &NumberFieldChange, _, cx| {
                this.value = change.value;
                cx.notify();
            }))
    }
}

struct Colors {
    foreground: Hsla,
    background: Hsla,
    hover: Hsla,
    active: Hsla,
    disabled: Hsla,
}
fn stepper(label: &'static str, icon: &'static str, colors: &Colors) -> NumberFieldStepper {
    let hover = colors.hover;
    let active = colors.active;
    let disabled = colors.disabled;
    NumberFieldStepper::new(label)
        .w(px(32.))
        .h_full()
        .p_0()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(colors.foreground)
        .rounded_none()
        .bg(colors.background)
        .bg_clip_padding()
        .text_color(colors.foreground)
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(active))
        .when_disabled(move |style| style.border_color(disabled).text_color(disabled))
        .child(svg().data(icon.as_bytes()).size(px(16.)))
}
