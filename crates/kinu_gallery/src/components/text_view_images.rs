use crate::ui::text_view::TextView;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window};
use kinu_ui::TextViewState;

pub struct ImagePreview { state: Entity<TextViewState> }
impl ImagePreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| TextViewState::markdown("![GitHub profile image](https://avatars.githubusercontent.com/u/72184287?v=4)\n\nAn image keeps its aspect ratio and fits the width of its reading surface.", cx)) }
    }
}
impl Render for ImagePreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { TextView::new(&self.state).w_full() }
}
