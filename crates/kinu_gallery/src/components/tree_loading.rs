use crate::ui::tree::Tree;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{TreeItem, TreeState};
use crate::ui::button::Button;
use gpui::{ParentElement as _, div};

pub struct TreeLoadingPreview {
    state: Entity<TreeState>,
}
impl TreeLoadingPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            let mut state = TreeState::new(cx);
            state.set_items(vec![TreeItem::new("assets", "assets").folder(true).expanded(true)], cx)
                .expect("Unique folder id");
            state
        });
        Self { state }
    }
}
impl Render for TreeLoadingPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        div().flex().flex_col().gap(px(12.)).w_full()
            .child(Button::new("load-files").accessibility_label("Load children").self_start().child("Load children").on_click(move |_, _, cx| {
                state.update(cx, |state, cx| {
                    state.set_children(&"assets".into(), vec![
                        TreeItem::new("assets/logo.svg", "logo.svg"),
                        TreeItem::new("assets/theme.toml", "theme.toml"),
                    ], cx).expect("Unique loaded child ids");
                });
            }))
            .child(Tree::new(&self.state).accessibility_label("Loadable folder").w_full().h(px(180.)))
    }
}
