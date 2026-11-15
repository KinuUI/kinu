use crate::ui::editor::Editor;
use crate::ui::utils::presentation::ControlSize;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::EditorState;

pub struct EditorCompactPreview {
    editor: Entity<EditorState>,
}
impl EditorCompactPreview {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(
                "fn main() {\n    println!(\"Hello, Kinu!\");\n}\n",
                window,
                cx,
            );
            editor.set_accessibility_label("Compact source editor", cx);
            editor
        });
        Self { editor }
    }
}
impl Render for EditorCompactPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.editor)
            .size(ControlSize::Compact)
            .h(px(160.))
            .w_full()
    }
}
