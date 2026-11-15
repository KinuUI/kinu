use crate::ui::tree::Tree;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{TreeItem, TreeState};
use crate::ui::context_menu::context_menu;
use gpui::{ParentElement as _, SharedString, div};
use kinu_ui::MenuItem;

pub struct TreeContextMenuPreview {
    state: Entity<TreeState>,
    open: Option<SharedString>,
}
impl TreeContextMenuPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            let mut state = TreeState::new(cx);
            state.set_items(vec![
                TreeItem::new("src", "src").expanded(true).child(TreeItem::new("src/main.rs", "main.rs")),
                TreeItem::new("Cargo.toml", "Cargo.toml"),
            ], cx).expect("Unique tree ids");
            state
        });
        Self { state, open: None }
    }
}
impl Render for TreeContextMenuPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        let open = self.open.clone();
        Tree::new(&self.state).accessibility_label("Context menu files")
            .decorate_row(move |row, entry, _, window, cx| {
                let id = entry.item().id.clone();
                let owner = owner.clone();
                context_menu((gpui::ElementId::from(id.clone()), "file-menu"), open.as_ref() == Some(&id), div().w_full().h_full().child(row), window, cx)
                    .content(div().w(px(200.)))
                    .item(MenuItem::new("copy-path", id.clone(), "Copy path"))
                    .on_invoke(|path: &SharedString, _, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string(path.to_string())))
                    .on_open_change(move |open, _, _, cx| {
                        if let Some(owner) = owner.upgrade() {
                            owner.update(cx, |this, cx| { this.open = open.then(|| id.clone()); cx.notify(); });
                        }
                    }).into_any_element()
            }).w_full().h(px(220.))
    }
}
