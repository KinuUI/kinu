use crate::ui::input::Input;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct FlowInputAnatomy {
    value: SharedString,
}
impl FlowInputAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for FlowInputAnatomy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Input::new("email", self.value.clone())
            .placeholder("you@company.com")
            .accessibility_label("Email")
            .max_w(px(320.))
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }))
    }
}
