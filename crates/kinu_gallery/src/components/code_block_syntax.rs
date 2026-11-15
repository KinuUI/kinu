use crate::ui::code_block::CodeBlock;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Task, Window};
use kinu_ui::{CodeBlockState, syntax::{LanguageRegistry, Rope, SyntaxSnapshot}};
use std::sync::{Arc, atomic::AtomicBool};
const SOURCE: &str = "fn main() {\n    let greeting = \"Hello, Kinu!\";\n    println!(\"{greeting}\");\n}\n";
pub struct CodeBlockSyntaxPreview { state: Entity<CodeBlockState>, _highlight: Task<()> }
impl CodeBlockSyntaxPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| CodeBlockState::new(SOURCE, cx));
        let target = state.downgrade();
        let work = cx.background_executor().spawn(async move {
            let languages = Arc::new(LanguageRegistry::with_builtins().expect("Bundled language queries"));
            let language = languages.language("rust").expect("Registered Rust grammar");
            SyntaxSnapshot::parse_with_registry(&languages, language, Rope::from_str(SOURCE), 0, None, None, &AtomicBool::new(false))
                .expect("Valid source highlight snapshot")
        });
        let highlight = cx.spawn(async move |_, cx| {
            let snapshot = work.await;
            if let Some(target) = target.upgrade() {
                let _ = target.update(cx, |state, cx| state.set_syntax_snapshot(snapshot, cx).expect("Matching source snapshot"));
            }
        });
        Self { state, _highlight: highlight }
    }
}
impl Render for CodeBlockSyntaxPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CodeBlock::new(&self.state).title("src/main.rs").line_numbers(true).copy_button(true).w_full()
    }
}
