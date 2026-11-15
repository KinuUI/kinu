use crate::ui::code_block::CodeBlock;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window};
use kinu_ui::CodeBlockState;

const SOURCE: &str = r#"$ cargo add serde serde_json
    Updating crates.io index
      Adding serde v1.0 to dependencies
      Adding serde_json v1.0 to dependencies
    Updating crates.io index
     Locking 7 packages to latest compatible versions"#;

pub struct CodeBlockHeaderPreview {
    state: Entity<CodeBlockState>,
}
impl CodeBlockHeaderPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| CodeBlockState::new(SOURCE, cx)) }
    }
}
impl Render for CodeBlockHeaderPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CodeBlock::new(&self.state)
            .title("Terminal")
            .copy_button(true)
            .w_full()
    }
}
