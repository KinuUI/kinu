use crate::ui::code_block::CodeBlock;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window};
use kinu_ui::CodeBlockState;
use kinu_ui::CodeBlockLineVariant;

const SOURCE: &str = r#"fn greeting(name: &str) -> String {
    format!("Hello, {name}")
    format!("Hello, {name}!")
}"#;

pub struct CodeBlockDiffPreview {
    state: Entity<CodeBlockState>,
}
impl CodeBlockDiffPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| CodeBlockState::new(SOURCE, cx)) }
    }
}
impl Render for CodeBlockDiffPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CodeBlock::new(&self.state)
            .title("src/greeting.rs")
            .line_numbers(true)
            .line_variant(1, CodeBlockLineVariant::Removed)
            .line_variant(2, CodeBlockLineVariant::Added)
            .w_full()
    }
}
