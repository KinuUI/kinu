use crate::ui::tree::Tree;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{TreeItem, TreeState};
use crate::ui::utils::presentation::ControlSize;

pub struct TreeCompactPreview {
    state: Entity<TreeState>,
}
impl TreeCompactPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            let mut state = TreeState::new(cx);
            state.set_items(vec![
                TreeItem::new("src", "src").expanded(true).children([
                    TreeItem::new("src/components", "components").expanded(true).children([
                        TreeItem::new("src/components/button.rs", "button.rs"),
                        TreeItem::new("src/components/tree.rs", "tree.rs"),
                    ]),
                    TreeItem::new("src/main.rs", "main.rs"),
                ]),
                TreeItem::new("assets", "assets").folder(true),
                TreeItem::new("Cargo.toml", "Cargo.toml"),
                TreeItem::new("README.md", "README.md"),
                TreeItem::new("private", "Private files").disabled(true),
            ], cx).expect("Unique example tree ids");
            state
        });
        Self { state }
    }
}
impl Render for TreeCompactPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tree::new(&self.state)
            .size(ControlSize::Compact)
            .accessibility_label("Compact project files")
            .w_full()
            .h(px(280.))
    }
}
