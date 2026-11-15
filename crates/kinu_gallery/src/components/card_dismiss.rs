use crate::ui::card::{Card, CardGroup, CardOrientation};
use gpui::{Context, IntoElement, Render, Styled, Window, px};
pub struct CardDismissPreview {
    items: Vec<usize>,
}
impl CardDismissPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            items: vec![0, 1, 2],
        }
    }
}
impl Render for CardDismissPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut group = CardGroup::new("dismissible")
            .orientation(CardOrientation::Inline)
            .w_full()
            .max_w(px(520.));
        for index in self.items.clone() {
            let view = cx.entity().downgrade();
            let title = match index {
                0 => "Kinu motion",
                1 => "Accessible by default",
                _ => "Yours to theme",
            };
            group = group.card(
                Card::new(("dismissible", index), title)
                    .description("Hover or focus to reveal the dismiss action")
                    .on_dismiss(move |_, cx| {
                        if let Some(view) = view.upgrade() {
                            view.update(cx, |state, cx| {
                                state.items.retain(|item| *item != index);
                                cx.notify();
                            });
                        }
                    }),
            );
        }
        group
    }
}
