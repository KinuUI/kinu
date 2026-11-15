use crate::ui::utils::presentation::{ThemeScheme, ControlSize, ComponentTheme};
use crate::ui::tabs::{Tab, Tabs};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::ColorScheme;

pub struct TabsCompactPreview {
    selected: usize,
}
impl TabsCompactPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { selected: 0 }
    }
}
impl Render for TabsCompactPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let metrics = tokens.size.metrics(&tokens);
        let mut tabs = Tabs::new("workspace-tabs", Some(self.selected))
            .accessibility_label("Workspace sections")
            .tokens(tokens.clone())
            .on_change(cx.listener(|this, value: &usize, _, cx| {
                this.selected = *value;
                cx.notify();
            }));
        for (index, label) in ["Teamspaces", "Recents", "Favorites", "Shared"]
            .into_iter()
            .enumerate()
        {
            let panel = div()
                .px(px(12.))
                .font_family(tokens.typography.family.clone())
                .font_variations(tokens.typography.normal.variations())
                .text_size(px(metrics.text_size))
                .line_height(px(metrics.line_height))
                .text_color(gpui::Hsla::from(colors.muted_foreground))
                .child(format!("{label} content goes here."));
            let item = Tab::new(("workspace-tab", index), index, label, panel);
            tabs = tabs.item(item);
        }
        div().w_full().child(tabs)
    }
}
