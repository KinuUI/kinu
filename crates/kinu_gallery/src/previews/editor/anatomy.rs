use crate::theme::Theme;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Window, prelude::*, px};
use kinu_ui::{Editor, EditorState};

pub struct EditorExample {
    state: Entity<EditorState>,
}
impl EditorExample {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            let mut state = EditorState::new("Hello, Kinu!", window, cx);
            state.set_accessibility_label("Editor", cx);
            state
        });
        Self { state }
    }
}
impl Render for EditorExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.state)
            .font_family(Theme::current(window, cx).font_mono)
            .w_full().h(px(240.))
    }
}
