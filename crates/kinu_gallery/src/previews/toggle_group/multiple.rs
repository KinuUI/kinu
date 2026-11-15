use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, prelude::*, px, transparent_black};
use kinu_ui::{ColorScheme, Selection, ToggleGroup, ToggleGroupItem};

pub struct MultipleToggleGroup {
    selection: Selection<u8>,
}
impl MultipleToggleGroup {
    pub fn new() -> Self {
        Self {
            selection: Selection::Multiple(vec![0, 1]),
        }
    }
}
impl Render for MultipleToggleGroup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let selected_glyph: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        let mut group = ToggleGroup::new("format", self.selection.clone())
            .accessibility_label("Text formatting options")
            .flex()
            .self_start()
            .w_auto()
            .gap(px(1.))
            .p(px(1.))
            .border_1()
            .rounded_none()
            .border_color(foreground)
            .on_change(cx.listener(|this, selection: &Selection<u8>, _, cx| {
                this.selection = selection.clone();
                cx.notify();
            }));
        for (value, label, icon) in [
            (0u8, "Bold", IconName::BoldFilled),
            (1u8, "Italic", IconName::ItalicFilled),
            (2u8, "Underline", IconName::UnderlineFilled),
        ] {
            let pressed = self.selection.contains(&value);
            let glyph = if pressed { selected_glyph } else { foreground };
            let mut item = ToggleGroupItem::new(("format-option", value as usize), value)
                .accessibility_label(label)
                .relative()
                .size(px(32.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_none()
                .bg(if pressed {
                    foreground
                } else {
                    transparent_black()
                })
                .text_color(glyph)
                .hover(move |style| style.bg(if pressed { foreground } else { hover }))
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(1.))
                        .outline_color(foreground)
                })
                .child(Icon::new(icon).size(16.).text_color(glyph));
            if !pressed {
                item = item.active(move |style| style.bg(active));
            }
            group = group.item(item);
        }
        group
    }
}
