use crate::ui::tree::Tree;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{TreeItem, TreeState};

pub struct TreeAnatomyPreview {
    state: Entity<TreeState>,
}
impl TreeAnatomyPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            let mut state = TreeState::new(cx);
            state.set_items(vec![TreeItem::new("src", "src").expanded(true).child(TreeItem::new("src/main.rs", "main.rs"))], cx).expect("Unique example tree ids");
            state
        });
        Self { state }
    }
}
impl Render for TreeAnatomyPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tree::new(&self.state)
            .accessibility_label("Project files")
            .w_full()
            .h(px(280.))
    }
}
