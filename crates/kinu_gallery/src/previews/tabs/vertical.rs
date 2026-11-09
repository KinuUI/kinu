use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px};
use kinu_ui::{Button, ColorScheme, TabActivation, TabItem, Tabs};

pub struct VerticalTabs {
    selected: u8,
}
impl VerticalTabs {
    pub fn new() -> Self {
        Self { selected: 0 }
    }
}
impl Render for VerticalTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let muted: Hsla = Oklcha::new(if dark { 0.87 } else { 0.439 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let mut tabs = Tabs::new("workspace", Some(self.selected))
            .activation(TabActivation::Manual)
            .orientation(gpui::Orientation::Vertical)
            .accessibility_label("Workspace")
            .flex()
            .w_full()
            .max_w(px(320.))
            .list(div().flex().gap(px(4.)).flex_col().flex_none())
            .on_change(cx.listener(|this, value: &u8, _, cx| {
                this.selected = *value;
                cx.notify();
            }));
        for (value, label, text) in [
            (0u8, "Overview", "Workspace stats and activity."),
            (1, "Projects", "Milestones and deadlines."),
            (2, "Account", "Profile and preferences."),
        ] {
            let active = self.selected == value;
            let trigger = Button::new(("tab", value as usize))
                .accessibility_label(label)
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .h(px(33.))
                .px(px(8.))
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::NORMAL)
                .whitespace_nowrap()
                .text_color(if active { foreground } else { muted })
                .hover(move |style| style.text_color(foreground))
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(foreground)
                })
                .when(active, |trigger| {
                    trigger.child(
                        div()
                            .absolute()
                            .inset_0()
                            .border_t_1()
                            .border_l_1()
                            .border_r_1()
                            .border_color(foreground)
                            .bg(background),
                    )
                })
                .child(div().relative().child(label));
            let panel = div()
                .w_full()
                .flex_1()
                .min_w_0()
                .min_h(px(128.))
                .p(px(16.))
                .border_1()
                .border_color(foreground)
                .bg(background)
                .text_color(foreground)
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::NORMAL)
                .text_center()
                .flex()
                .items_center()
                .justify_center()
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(foreground)
                })
                .child(text);
            tabs = tabs.item(TabItem::new(
                ("section", value as usize),
                value,
                trigger,
                panel,
            ));
        }
        tabs
    }
}
