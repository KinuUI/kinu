use crate::ui::editor::Editor;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::EditorState;

pub struct EditorReadonlyPreview {
    editor: Entity<EditorState>,
}
impl EditorReadonlyPreview {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(
                "fn main() {\n    println!(\"Hello, Kinu!\");\n}\n",
                window,
                cx,
            );
            editor.set_accessibility_label("Read-only source editor", cx);
            editor.set_read_only(true, window, cx);
            editor
        });
        Self { editor }
    }
}
impl Render for EditorReadonlyPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.editor)
            .h(px(160.))
            .w_full()
    }
}
