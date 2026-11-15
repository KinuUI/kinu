use crate::ui::{button::Button, text_view::TextView};
use gpui::{prelude::*, AppContext, Context, Entity, IntoElement, Render, Window};
use kinu_ui::{TextViewNodeKind, TextViewState};

pub struct CustomNodePreview { state: Entity<TextViewState>, count: usize }
impl CustomNodePreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| TextViewState::markdown("## Content and controls\n\nA Rust renderer can insert a native component into a document.\n\n```button\nAdd item\n```\n\nThe surrounding text keeps its normal typography.", cx)), count: 0 }
    }
}
impl Render for CustomNodePreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        let count = self.count;
        TextView::new(&self.state).w_full().render_node(move |node, _, _| {
            if let TextViewNodeKind::Code { language: Some(language), text, .. } = &node.kind
                && language.as_ref() == "button" {
                let owner = owner.clone();
                return Some(Button::new("embedded-counter").accessibility_label("Add item").child(format!("{text} ({count})"))
                    .on_click(move |_, _, cx| { if let Some(owner) = owner.upgrade() { owner.update(cx, |view, cx| { view.count += 1; cx.notify(); }); } }).into_any_element());
            }
            None
        })
    }
}
