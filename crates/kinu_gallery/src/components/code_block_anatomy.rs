use crate::ui::code_block::CodeBlock;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window};
use kinu_ui::CodeBlockState;

const SOURCE: &str = "fn main() {\n    println!(\"Hello, Kinu!\");\n}\n";

pub struct CodeBlockAnatomyPreview {
    state: Entity<CodeBlockState>,
}
impl CodeBlockAnatomyPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| CodeBlockState::new(SOURCE, cx)) }
    }
}
impl Render for CodeBlockAnatomyPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CodeBlock::new(&self.state)
            .title("main.rs")
            .copy_button(true)
            .w_full()
    }
}
