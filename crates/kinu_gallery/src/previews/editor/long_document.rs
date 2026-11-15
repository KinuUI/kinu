use crate::theme::Theme;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Window, prelude::*, px};
use kinu_ui::{Editor, EditorState};

pub struct LongDocument {
    state: Entity<EditorState>,
}
impl LongDocument {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = (0..100_000)
            .map(|row| format!("Line {:06}: editable document content", row + 1))
            .collect::<Vec<_>>()
            .join("\n");
        let state = cx.new(|cx| {
            let mut state = EditorState::new(&text, window, cx);
            state.set_accessibility_label("Large document editor", cx);
            state
        });
        Self { state }
    }
}
impl Render for LongDocument {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.state)
            .font_family(Theme::current(window, cx).font_mono)
            .w_full()
            .h(px(300.))
            .text_size(px(14.))
            .line_height(px(20.))
    }
}
