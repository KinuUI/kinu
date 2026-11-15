use crate::ui::code_block::{CodeBlock, CodeBlockVariant};
use crate::ui::utils::presentation::ControlSize;
use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::CodeBlockState;

const INSTALL: &str = r#"$ cargo add serde serde_json
    Updating crates.io index
      Adding serde v1.0 to dependencies
      Adding serde_json v1.0 to dependencies
    Updating crates.io index
     Locking 7 packages to latest compatible versions"#;
const ERROR: &str = r#"thread 'main' panicked at src/main.rs:18:22:
called `Result::unwrap()` on an `Err` value: missing configuration key `messages`
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace"#;

pub struct CodeBlockCompactDestructivePreview {
    install: Entity<CodeBlockState>,
    error: Entity<CodeBlockState>,
}
impl CodeBlockCompactDestructivePreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            install: cx.new(|cx| CodeBlockState::new(INSTALL, cx)),
            error: cx.new(|cx| CodeBlockState::new(ERROR, cx)),
        }
    }
}
impl Render for CodeBlockCompactDestructivePreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap(px(16.)).w_full()
            .child(CodeBlock::new(&self.install)
                .size(ControlSize::Compact)
                .title("cargo add serde serde_json")
                .copy_button(true)
                .wrap(true)
                .w_full())
            .child(CodeBlock::new(&self.error)
                .size(ControlSize::Compact)
                .variant(CodeBlockVariant::Destructive)
                .wrap(true)
                .w_full())
    }
}
