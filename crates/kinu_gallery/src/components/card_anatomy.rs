use crate::ui::card::{Card, CardButton};
use gpui::{Context, IntoElement, Render, Styled, Window, px};
pub struct FlowCardAnatomy;
impl FlowCardAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowCardAnatomy {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Card::new("workspace", "A quieter workspace")
            .description("Everything you need, without the noise.")
            .footer(CardButton::new("start", "Get started"))
            .max_w(px(360.))
    }
}
