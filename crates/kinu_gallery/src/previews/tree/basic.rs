use crate::ui::icon::{Icon, IconName};
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use kinu_ui::{Tree, TreeItem, TreeState};

pub struct BasicTree { state: Entity<TreeState> }
impl BasicTree {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| { let mut state = TreeState::new(cx); state.set_items(vec![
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
            ], cx).expect("Unique tree ids"); state }) }
    }
}
impl Render for BasicTree {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tree::new(&self.state).accessibility_label("Files").row_height(px(28.))
            .item(|_, entry, facts, _, _| div().h_full().flex().items_center().gap(px(6.))
                .pl(px(8. + entry.depth() as f32 * 16.))
                .bg(if facts.selected { gpui::Hsla::from(gpui::rgba(0x77777733)) } else { gpui::transparent_black() })
                .child(Icon::new(if entry.is_folder() { if entry.is_expanded() { IconName::FolderOpen } else { IconName::Folder } } else { IconName::File }).size(16.))
                .child(entry.item().label.clone()).into_any_element())
            .w_full().h(px(240.))
    }
}
