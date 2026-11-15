use crate::ui::code_block::CodeBlock;
use crate::ui::icon::{Icon, IconName};
use crate::ui::toggle::{Toggle, ToggleSize};
use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::CodeBlockState;

const SOURCE: &str = r#"fn main() {
    let greeting = format!("Hello, {}! Your changes have been saved and are ready to share with every member of the Kinu workspace.", "Kinu");
    println!("{greeting}");
}"#;

pub struct CodeBlockWrapPreview {
    state: Entity<CodeBlockState>,
    wrap: bool,
}
impl CodeBlockWrapPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| CodeBlockState::new(SOURCE, cx)), wrap: false }
    }
}
impl Render for CodeBlockWrapPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        let wrap = self.wrap;
        CodeBlock::new(&self.state)
            .title("src/main.rs")
            .copy_button(true)
            .line_numbers(true)
            .wrap(self.wrap)
            .actions(move |_, _| {
                let owner = owner.clone();
                div().flex().items_center().gap(px(4.)).child(
                    Toggle::new("wrap-lines", wrap)
                        .size(ToggleSize::Sm)
                        .icon_only(true)
                        .accessibility_label("Wrap lines")
                        .child(Icon::new(IconName::WrapText))
                        .on_change(move |wrap, _, cx| {
                            if let Some(owner) = owner.upgrade() {
                                owner.update(cx, |this, cx| {
                                    this.wrap = *wrap;
                                    cx.notify();
                                });
                            }
                        }),
                )
            })
            .w_full()
    }
}
