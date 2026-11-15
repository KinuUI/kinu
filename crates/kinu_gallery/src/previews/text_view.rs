use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::{TextView, TextViewState};

pub struct BasicTextView { state: Entity<TextViewState> }
impl BasicTextView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| TextViewState::markdown("# Native formatted text\n\nSelect and copy **formatted text**, including `inline code`.\n\n## Structured content\n\n- Markdown and HTML\n- Native text selection\n\n> The application owns the document.\n\n```rust\nlet message = \"Hello, Kinu!\";\n```\n\n| Name | Value |\n| --- | --- |\n| Kinu | Rust |", cx)) }
    }
}
impl Render for BasicTextView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        TextView::new(&self.state).text_size(px(14.)).line_height(px(22.)).w_full()
    }
}
