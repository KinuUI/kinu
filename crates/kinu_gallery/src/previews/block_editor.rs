use gpui::AppContext;
use gpui::{Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{
    EditorSession,
    block_editor::{BlockEditor, BlockEditorState, MarkdownDocument},
};
pub struct BasicBlockEditor {
    state: Entity<BlockEditorState>,
}
impl BasicBlockEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = EditorSession::new(
            MarkdownDocument::new(
                "# A shared document\n\nEdit **formatted text** and 日本語🙂 directly.\n\n| Part | Value |\n|---|---|\n| Source | Markdown |\n\n```rust\nlet ready = true;\n```",
            ),
            cx,
        );
        Self {
            state: cx.new(|cx| {
                BlockEditorState::new(session, window, cx).expect("Valid Markdown document")
            }),
        }
    }
}
impl Render for BasicBlockEditor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        BlockEditor::new(&self.state)
            .viewport_height(px(400.))
            .w_full()
    }
}
