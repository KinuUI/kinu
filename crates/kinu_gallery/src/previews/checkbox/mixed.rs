use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, prelude::*, px};
use kinu_ui::{CheckState, Checkbox, ColorScheme, Field, FieldLabel};

pub struct MixedCheckbox {
    state: CheckState,
}
impl MixedCheckbox {
    pub fn new() -> Self {
        Self {
            state: CheckState::Mixed,
        }
    }
}
impl Render for MixedCheckbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(0.145, 0., 0., 1.).into();
        let white: Hsla = Oklcha::new(1., 0., 0., 1.).into();
        let foreground = if dark { white } else { ink };
        let background = if self.state == CheckState::Unchecked {
            if dark { ink } else { white }
        } else {
            foreground
        };
        let glyph = if dark { ink } else { white };
        let control = Checkbox::new("notifications-control", self.state)
            .size(px(16.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(foreground)
            .rounded_none()
            .bg(background)
            .text_color(glyph)
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(2.))
                    .outline_color(foreground)
            })
            .when(self.state != CheckState::Unchecked, |control| {
                control.child(
                    Icon::new(if self.state == CheckState::Mixed {
                        IconName::MinusThick
                    } else {
                        IconName::Check
                    })
                    .size(16.)
                    .text_color(glyph),
                )
            })
            .on_change(cx.listener(|this, state: &CheckState, _, cx| {
                this.state = *state;
                cx.notify();
            }));
        Field::new("notifications-field", control)
            .label(FieldLabel::new("Select all notifications"))
            .flex()
            .flex_row_reverse()
            .items_center()
            .gap(px(8.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(foreground)
    }
}
