use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Window, prelude::*};
use gpui::{div, px};

#[derive(Default)]
pub struct ButtonSizeExample;
impl ButtonSizeExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonSizeExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(32.))
            .children(
                [
                    ("Extra Small", ButtonSize::Xs, ButtonSize::IconXs),
                    ("Small", ButtonSize::Sm, ButtonSize::IconSm),
                    ("Default", ButtonSize::Default, ButtonSize::Icon),
                    ("Large", ButtonSize::Lg, ButtonSize::IconLg),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (label, text_size, icon_size))| {
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .child(
                            Button::new(("text", i))
                                .variant(ButtonVariant::Outline)
                                .size(text_size)
                                .child(gpui::text!(label)),
                        )
                        .child(
                            Button::new(("icon", i))
                                .variant(ButtonVariant::Outline)
                                .size(icon_size)
                                .accessibility_label("Submit")
                                .child(Icon::new(IconName::ArrowUpRight)),
                        )
                }),
            )
    }
}
