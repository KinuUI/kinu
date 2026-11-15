use crate::ui::code_block::CodeBlock;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window};
use kinu_ui::CodeBlockState;
use kinu_ui::CodeBlockLineVariant;

const SOURCE: &str = r#"use std::time::Duration;

fn main() {
    let delay = Duration::from_millis(200);
    let messages = ["Hello", "Kinu"];

    for message in messages {
        println!("{message}");
        std::thread::sleep(delay);
    }
}"#;

pub struct CodeBlockLinesPreview {
    state: Entity<CodeBlockState>,
}
impl CodeBlockLinesPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| CodeBlockState::new(SOURCE, cx)) }
    }
}
impl Render for CodeBlockLinesPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CodeBlock::new(&self.state)
            .line_numbers(true)
            .start_line(42)
            .line_variant(5, CodeBlockLineVariant::Highlighted)
            .line_variant(6, CodeBlockLineVariant::Highlighted)
            .line_variant(7, CodeBlockLineVariant::Highlighted)
            .line_variant(8, CodeBlockLineVariant::Highlighted)
            .w_full()
    }
}
