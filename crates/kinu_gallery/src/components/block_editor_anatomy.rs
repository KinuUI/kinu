use crate::ui::block_editor::BlockEditor;
use gpui::{Entity, IntoElement};
use kinu_ui::block_editor::BlockEditorState;

pub fn anatomy(state: &Entity<BlockEditorState>) -> impl IntoElement {
    BlockEditor::new(state)
}
