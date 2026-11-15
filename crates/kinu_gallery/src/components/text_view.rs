use crate::ui::text_view::TextView;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Task, Window};
use kinu_ui::{TextViewState, syntax::LanguageRegistry};
use std::sync::Arc;

const DOCUMENT: &str = r#"# A place for your thoughts

Readable interfaces start with **clear hierarchy**, quiet surfaces, and room to breathe. This paragraph combines *emphasis*, a [link](https://www.fluidfunctionalism.com/docs/typography), and `inline code` without changing its rhythm.

## Keep the essentials

- One source of truth for your theme
- Native text selection across blocks
  - Including nested lists and 日本語の文章
  - With the same typography as your controls

> Good typography makes the structure visible before you read a word.

### Ready to build

- [x] Choose a type scale
- [x] Share your colors
- [ ] Write something useful

| Element | Role | Size |
| :--- | :--- | ---: |
| Heading | Display | 28 px |
| Paragraph | Body | 13 px |
| Code | Caption | 12 px |

```rust
fn main() {
    println!("Hello, Kinu!");
}
```

---

Your content, your theme. Select text across the paragraph, table, and code block, then copy it.
"#;

pub struct TextViewPreview { state: Entity<TextViewState>, _languages: Task<()> }
impl TextViewPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| TextViewState::markdown(DOCUMENT, cx));
        let target = state.downgrade();
        let work = cx.background_spawn(async { Arc::new(LanguageRegistry::with_builtins().expect("Bundled syntax queries")) });
        let languages = cx.spawn(async move |_, cx| {
            let languages = work.await;
            if let Some(target) = target.upgrade() { let _ = target.update(cx, |state, cx| state.set_languages(languages, cx)); }
        });
        Self { state, _languages: languages }
    }
}
impl Render for TextViewPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        TextView::new(&self.state).w_full()
    }
}
