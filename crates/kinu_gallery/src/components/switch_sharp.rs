use crate::ui::utils::presentation::{Shape, ComponentTheme};
use crate::ui::switch::Switch;
use gpui::{Context, IntoElement, Render, Window};

pub struct SwitchSharpPreview {
    checked: bool,
}
impl SwitchSharpPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { checked: false }
    }
}
impl Render for SwitchSharpPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.shape = Shape::Sharp;
        Switch::new("notifications", self.checked)
            .label("Notifications")
            .tokens(tokens.clone())
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                this.checked = *checked;
                cx.notify();
            }))
    }
}
