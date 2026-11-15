use crate::ui::alert::{Alert, AlertVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct DestructiveAlertExample;
impl DestructiveAlertExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for DestructiveAlertExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(576.)).child(
            Alert::new("payment-error")
                .variant(AlertVariant::Destructive)
                .icon(Icon::new(IconName::CircleAlert))
                .title("Unable to process your payment.")
                .description("Please verify your billing information and try again."),
        )
    }
}
