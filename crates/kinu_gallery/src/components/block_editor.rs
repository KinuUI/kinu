use crate::ui::block_editor::BlockEditor;
use gpui::AppContext;
use gpui::{Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{
    EditorSession,
    block_editor::{BlockEditorState, MarkdownDocument},
};

const DOCUMENT: &str = "# A place for your thoughts\n\nWrite **clearly**, keep *context*, and make room for 日本語🙂.\n\n## Keep the essentials\n\n- [x] One shared Markdown document\n- [ ] Text, tables, and code together\n\n| Element | Purpose |\n| :--- | :--- |\n| Heading | Structure |\n| Paragraph | Ideas |\n\n```rust\nfn main() {\n    println!(\"Hello, Kinu!\");\n}\n```\n\nYour content, your theme.";

pub struct BlockEditorPreview {
    state: Entity<BlockEditorState>,
}
impl BlockEditorPreview {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = EditorSession::new(MarkdownDocument::new(DOCUMENT), cx);
        let languages = std::sync::Arc::new(
            kinu_ui::syntax::LanguageRegistry::with_rust().expect("Bundled Rust syntax queries"),
        );
        let state = cx.new(|cx| {
            let mut state = BlockEditorState::new(session, window, cx).expect("Valid Markdown document");
            state.set_languages(languages, cx);
            state
        });
        Self { state }
    }
}
impl Render for BlockEditorPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        BlockEditor::new(&self.state)
            .viewport_height(px(440.))
            .w_full()
    }
}
