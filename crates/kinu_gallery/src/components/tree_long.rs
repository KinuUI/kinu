use crate::ui::tree::Tree;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{TreeItem, TreeState};

pub struct TreeLongPreview {
    state: Entity<TreeState>,
}
impl TreeLongPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            let mut state = TreeState::new(cx);
            state.set_items((0..10).map(|folder| TreeItem::new(format!("folder-{folder}"), format!("Folder {folder:02}")).expanded(true).children((0..1000).map(|file| TreeItem::new(format!("{folder}/{file}"), format!("file-{file:04}.rs"))))).collect(), cx).expect("Unique example tree ids");
            state
        });
        Self { state }
    }
}
impl Render for TreeLongPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tree::new(&self.state)
            .accessibility_label("Large project files")
            .w_full()
            .h(px(280.))
    }
}
