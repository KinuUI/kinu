use crate::ui::{block_editor::BlockEditor, utils::presentation::ControlSize};
use gpui::AppContext;
use gpui::{Context, Entity, IntoElement, Render, Window, px};
use kinu_ui::{
    EditorSession,
    block_editor::{BlockEditorState, MarkdownDocument},
};
pub struct CompactBlockEditor {
    state: Entity<BlockEditorState>,
}
impl CompactBlockEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = EditorSession::new(
            MarkdownDocument::new(
                "## Working notes\n\nA compact page with **shared typography** and editable text.\n\n| Task | Owner |\n|---|---|\n| Review | Design |\n| Ship | Engineering |",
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
impl Render for CompactBlockEditor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        BlockEditor::new(&self.state)
            .size(ControlSize::Compact)
            .viewport_height(px(260.))
    }
}
