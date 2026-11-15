use crate::ui::icon::{Icon, IconName};
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use kinu_ui::{Tree, TreeItem, TreeState};

pub struct LongTree { state: Entity<TreeState> }
impl LongTree {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| { let mut state = TreeState::new(cx); state.set_items((0..10000).map(|ix| TreeItem::new(format!("file-{ix}"), format!("File {ix:05}"))).collect(), cx).expect("Unique tree ids"); state }) }
    }
}
impl Render for LongTree {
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
