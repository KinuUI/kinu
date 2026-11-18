use gpui::{Entity, IntoElement};
use kinu_ui::block_editor::{BlockEditor, BlockEditorState};
pub fn anatomy(state: &Entity<BlockEditorState>) -> impl IntoElement {
    BlockEditor::new(state)
}
