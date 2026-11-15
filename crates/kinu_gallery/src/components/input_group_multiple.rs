use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use crate::ui::icon::IconName;
use crate::ui::input_group::{InputField, InputGroup};
use gpui::{Context, IntoElement, Render, SharedString, Window};

pub struct InputGroupMultiplePreview {
    value: SharedString,
    email: SharedString,
}
impl InputGroupMultiplePreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: "".into(),
            email: "".into(),
        }
    }
}
impl Render for InputGroupMultiplePreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Default;
        InputGroup::new("input-group")
            .tokens(tokens.clone())
            .field(
                InputField::new("search", "Name", self.value.clone())
                    .placeholder("Your name")
                    .icon(IconName::Search)
                    .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                        this.value = text.clone();
                        cx.notify();
                    })),
            )
            .field(
                InputField::new("email", "Email", self.email.clone())
                    .placeholder("you@example.com")
                    .icon(IconName::Mail)
                    .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                        this.email = text.clone();
                        cx.notify();
                    })),
            )
    }
}
