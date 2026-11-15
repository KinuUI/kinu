use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::tabs::{Tab, Tabs};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::ColorScheme;

pub struct TabsActiveLabelPreview {
    selected: usize,
}
impl TabsActiveLabelPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { selected: 0 }
    }
}
impl Render for TabsActiveLabelPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let metrics = tokens.size.metrics(&tokens);
        let mut tabs = Tabs::new("workspace-tabs", Some(self.selected))
            .accessibility_label("Workspace sections")
            .active_label(true)
            .on_change(cx.listener(|this, value: &usize, _, cx| {
                this.selected = *value;
                cx.notify();
            }));
        for (index, (label, icon)) in [
            ("Teamspaces", IconName::SquareLibrary),
            ("Recents", IconName::Clock),
            ("Favorites", IconName::Star),
            ("Shared", IconName::Users),
        ]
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
            let item = Tab::new(("workspace-tab", index), index, label, panel).icon(
                move |size, stroke, color| {
                    Icon::new(icon)
                        .stroke_width(stroke)
                        .size(f32::from(size))
                        .text_color(color)
                        .into_any_element()
                },
            );
            tabs = tabs.item(item);
        }
        div().w_full().child(tabs)
    }
}
