use crate::ui::toggle::{Toggle, ToggleSize, ToggleVariant};
use gpui::{Context, Render, Window, div, prelude::*, px};

pub struct ToggleSizesExample {
    pressed: Vec<ToggleSize>,
}

impl ToggleSizesExample {
    pub fn new() -> Self {
        Self {
            pressed: Vec::new(),
        }
    }
}

impl Render for ToggleSizesExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_center().gap(px(8.)).children(
            [
                ("small", ToggleSize::Sm),
                ("default", ToggleSize::Default),
                ("large", ToggleSize::Lg),
            ]
            .map(|(id, size)| {
                Toggle::new(id, self.pressed.contains(&size))
                    .variant(ToggleVariant::Outline)
                    .size(size)
                    .accessibility_label("Bold")
                    .child("Bold")
                    .on_change(cx.listener(move |this, pressed: &bool, _, cx| {
                        this.pressed.retain(|value| *value != size);
                        if *pressed {
                            this.pressed.push(size);
                        }
                        cx.notify();
                    }))
            }),
        )
    }
}
