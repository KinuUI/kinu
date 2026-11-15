use crate::ui::editor::Editor;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::EditorState;

pub struct EditorDisabledPreview {
    editor: Entity<EditorState>,
}
impl EditorDisabledPreview {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(
                "fn main() {\n    println!(\"Hello, Kinu!\");\n}\n",
                window,
                cx,
            );
            editor.set_accessibility_label("Disabled source editor", cx);
            editor.set_disabled(true, window, cx);
            editor
        });
        Self { editor }
    }
}
impl Render for EditorDisabledPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.editor)
            .h(px(160.))
            .w_full()
    }
}
