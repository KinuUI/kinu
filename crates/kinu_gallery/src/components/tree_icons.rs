use crate::ui::tree::Tree;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{TreeItem, TreeState};
use crate::theme::Theme;
use crate::ui::icon::{Icon, IconName};
use gpui::{ParentElement as _, div};

pub struct TreeIconsPreview {
    state: Entity<TreeState>,
}
impl TreeIconsPreview {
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
impl Render for TreeIconsPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tree::new(&self.state)
             .accessibility_label("Custom file icons")
            .icon(|entry, window, cx| {
                if entry.is_folder() {
                    Icon::new(if entry.is_expanded() { IconName::FolderCode } else { IconName::Folder }).size(16.).into_any_element()
                } else if entry.item().label.ends_with(".rs") {
                    div().size(px(16.)).flex().items_center().justify_center()
                        .text_size(px(9.)).text_color(Theme::current(window, cx).brand)
                        .child("RS").into_any_element()
                } else {
                    Icon::new(IconName::FileText).size(16.).into_any_element()
                }
            })
            .w_full()
            .h(px(280.))
    }
}
