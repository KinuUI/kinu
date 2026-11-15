use crate::ui::code_block::CodeBlock;
use crate::ui::utils::scroll_fade::scroll_fade;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::CodeBlockState;

pub struct CodeBlockHeightPreview {
    state: Entity<CodeBlockState>,
}
impl CodeBlockHeightPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let source = (0..40)
            .map(|index| format!("[{:02}] GET /api/chat 200 in {}ms", index + 1, 12 + (index * 7) % 40))
            .collect::<Vec<_>>()
            .join("\n");
        Self { state: cx.new(|cx| CodeBlockState::new(source.as_str(), cx)) }
    }
}
impl Render for CodeBlockHeightPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CodeBlock::new(&self.state)
            .title("Logs")
            .copy_button(true)
            .max_content_height(px(192.))
            .scroll_fade(scroll_fade(gpui::Axis::Vertical))
            .w_full()
    }
}
