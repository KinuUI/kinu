use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use crate::ui::input::Input;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct InputCompactPreview {
    value: SharedString,
}
impl InputCompactPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for InputCompactPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        Input::new("email", self.value.clone())
            .tokens(tokens.clone())
            .placeholder("you@company.com")
            .accessibility_label("Email")
            .max_w(px(320.))
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }))
    }
}
