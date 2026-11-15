use crate::ui::code_block::CodeBlock;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window};
use kinu_ui::CodeBlockState;

const SOURCE: &str = r#"$ cargo build
   Compiling kinu-app v0.1.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.2s

$ cargo test
running 3 tests
test settings::tests::load ... ok
test settings::tests::save ... ok
test settings::tests::round_trip ... ok

test result: ok. 3 passed; 0 failed"#;

pub struct CodeBlockPreview {
    state: Entity<CodeBlockState>,
}
impl CodeBlockPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| CodeBlockState::new(SOURCE, cx)) }
    }
}
impl Render for CodeBlockPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CodeBlock::new(&self.state)
            .w_full()
    }
}
