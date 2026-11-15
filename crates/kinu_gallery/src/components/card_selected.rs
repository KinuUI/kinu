use crate::ui::card::{Card, CardGroup, CardMedia, CardOrientation};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
pub struct CardSelectedPreview {
    selected: usize,
}
impl CardSelectedPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { selected: 1 }
    }
}
fn media_icon(index: usize) -> gpui::AnyElement {
    let name = match index {
        0 => IconName::Circle,
        1 => IconName::Shield,
        2 => IconName::Palette,
        _ => IconName::Moon,
    };
    Icon::new(name)
        .size(18.)
        .stroke_width(1.5)
        .into_any_element()
}

impl Render for CardSelectedPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut group = CardGroup::new("cards")
            .orientation(CardOrientation::Inline)
            .w_full();
        for (index, title, description) in [
            (
                0usize,
                "Kinu motion",
                "Spring-tuned transitions calibrated across three tiers",
            ),
            (
                1,
                "Accessible by default",
                "Focus-visible rings and ARIA roles in every part",
            ),
            (
                2,
                "Yours to theme",
                "Swap radius, icons, and primitive at runtime",
            ),
            (
                3,
                "Dark mode ready",
                "Tokens adapt to light and dark automatically",
            ),
        ] {
            let view = cx.entity().downgrade();
            group = group.card(
                Card::new(("feature", index), title)
                    .description(description)
                    .media(CardMedia::new(media_icon(index)))
                    .selected(self.selected == index)
                    .on_click(move |_, cx| {
                        if let Some(view) = view.upgrade() {
                            view.update(cx, |state, cx| {
                                state.selected = index;
                                cx.notify();
                            });
                        }
                    }),
            );
        }
        div().w_full().max_w(px(520.)).child(group)
    }
}
