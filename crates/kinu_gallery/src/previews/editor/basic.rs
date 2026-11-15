use crate::theme::Theme;
use crate::ui::icon::{Icon, IconName};
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Window, prelude::*, px};
use kinu_ui::{Editor, EditorState};
use kinu_ui::syntax::LanguageRegistry;
use std::sync::Arc;

const SAMPLE: &str = r#"fn main() {
    let greeting = "Hello, Kinu!";
    println!("{greeting}");

    // Unicode remains editable as text.
    let emoji = "🙂 👨‍👩‍👧‍👦";
    let combining = "é";
    let japanese = "こんにちは";

    let values = [1, 2, 3];
    for value in values {
        println!("value: {value}");
    }

    // A long line can be reached with horizontal scrolling.
    let long_line = "An editable line with enough content to extend beyond the viewport: alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega.";

    println!("{emoji} {combining} {japanese}");
    println!("{long_line}");
}"#;

pub struct BasicEditor {
    state: Entity<EditorState>,
}
impl BasicEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            let mut state = EditorState::new(SAMPLE, window, cx);
            state.set_accessibility_label("Code editor", cx);
            let languages = Arc::new(LanguageRegistry::with_builtins().expect("Bundled grammars and queries must be valid"));
            state.set_language_with_registry(languages, "rust", cx).expect("Registered Rust language");
            state
        });
        Self { state }
    }
}
impl Render for BasicEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        self.state.update(cx, |state, cx| {
            state.set_syntax_theme(theme.syntax_highlights(), cx);
        });
        Editor::new(&self.state)
            .fold_indicator(|state, _, _| {
                Icon::new(if state.folded { IconName::ChevronRight } else { IconName::ChevronDown })
                    .size(12.).into_any_element()
            })
            .font_family(Theme::current(window, cx).font_mono)
            .w_full()
            .h(px(240.))
            .text_size(px(14.))
            .line_height(px(20.))
    }
}
