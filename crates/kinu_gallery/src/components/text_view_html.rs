use crate::ui::text_view::TextView;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window};
use kinu_ui::TextViewState;

const HTML: &str = r#"<h2>A shared reading surface</h2>
<p>Render <strong>formatted HTML</strong> with the same hierarchy as Markdown. Inline <code>code</code>, <em>emphasis</em>, and links stay in the text flow.</p>
<blockquote><p>The content stays independent of its presentation.</p></blockquote>
<table><thead><tr><th>Format</th><th>Content</th></tr></thead><tbody><tr><td>Markdown</td><td>Headings, lists, tables and code</td></tr><tr><td>HTML</td><td>Structured formatted text</td></tr></tbody></table>"#;
pub struct HtmlPreview { state: Entity<TextViewState> }
impl HtmlPreview {
    pub fn new(cx: &mut Context<Self>) -> Self { Self { state: cx.new(|cx| TextViewState::html(HTML, cx)) } }
}
impl Render for HtmlPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { TextView::new(&self.state).w_full() }
}
