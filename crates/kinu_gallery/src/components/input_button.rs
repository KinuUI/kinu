use crate::ui::button::Button;
use crate::ui::input::Input;
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
pub struct InputButtonPreview {
    value: SharedString,
}
impl InputButtonPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for InputButtonPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap(px(8.))
            .w_full()
            .max_w(px(384.))
            .child(
                Input::new("email", self.value.clone())
                    .placeholder("you@company.com")
                    .accessibility_label("Email")
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.value = value.clone();
                        cx.notify();
                    })),
            )
            .child(Button::new("subscribe").label("Subscribe"))
    }
}
