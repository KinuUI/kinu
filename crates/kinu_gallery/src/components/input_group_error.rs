use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use crate::ui::icon::IconName;
use crate::ui::input_group::{InputField, InputGroup};
use gpui::{Context, IntoElement, Render, SharedString, Window};

pub struct InputGroupErrorPreview {
    value: SharedString,
}
impl InputGroupErrorPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: "bad@".into(),
        }
    }
}
impl Render for InputGroupErrorPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Default;
        InputGroup::new("input-group").tokens(tokens.clone()).field(
            InputField::new("search", "Email", self.value.clone())
                .placeholder("you@example.com")
                .icon(IconName::Mail)
                .error("Please enter a valid email address.")
                .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                    this.value = text.clone();
                    cx.notify();
                })),
        )
    }
}
