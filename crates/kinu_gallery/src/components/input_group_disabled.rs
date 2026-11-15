use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use crate::ui::icon::IconName;
use crate::ui::input_group::{InputField, InputGroup};
use gpui::{Context, IntoElement, Render, SharedString, Window};

pub struct InputGroupDisabledPreview {
    value: SharedString,
}
impl InputGroupDisabledPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for InputGroupDisabledPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Default;
        InputGroup::new("input-group").tokens(tokens.clone()).field(
            InputField::new("search", "Search", self.value.clone())
                .placeholder("Search teamspaces...")
                .icon(IconName::Search)
                .disabled(true)
                .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                    this.value = text.clone();
                    cx.notify();
                })),
        )
    }
}
