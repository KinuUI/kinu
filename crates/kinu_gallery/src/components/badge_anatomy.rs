use crate::ui::badge::Badge;
use gpui::{Context, IntoElement, Render, Window};
pub struct FlowBadgeAnatomy;
impl FlowBadgeAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowBadgeAnatomy {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Badge::new("New")
    }
}
