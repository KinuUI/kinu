use crate::ui::editor::Editor;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::EditorState;

pub struct EditorPreview {
    editor: Entity<EditorState>,
}
impl EditorPreview {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(
                "fn main() {\n    println!(\"Hello, Kinu!\");\n}\n",
                window,
                cx,
            );
            editor.set_accessibility_label("Source editor", cx);
            editor
        });
        Self { editor }
    }
}
impl Render for EditorPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.editor)
            .h(px(160.))
            .w_full()
    }
}
