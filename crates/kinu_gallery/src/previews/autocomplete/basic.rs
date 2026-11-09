use gpui::{
    Context, FontWeight, Hsla, IntoElement, Render, SharedString, StyleRefinement, Window, div,
    prelude::*, px, rgb, rgba,
};
use kinu_ui::{Autocomplete, AutocompleteItem, AutocompleteItemState, ColorScheme, Input};
pub struct BasicAutocomplete {
    value: SharedString,
    open: bool,
}
impl BasicAutocomplete {
    pub fn new() -> Self {
        Self {
            value: "".into(),
            open: false,
        }
    }
}
fn row(state: AutocompleteItemState, ink: Hsla, paper: Hsla) -> StyleRefinement {
    let mut style = div()
        .px(px(8.))
        .py(px(8.))
        .flex()
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(if state.highlighted { ink } else { paper })
        .text_color(if state.highlighted { paper } else { ink });
    style.style().clone()
}
impl Render for BasicAutocomplete {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x0a0a0a }).into();
        let paper: Hsla = rgb(if dark { 0x0a0a0a } else { 0xffffff }).into();
        let muted = rgb(if dark { 0xa3a3a3 } else { 0x737373 });
        let value_view = cx.entity().downgrade();
        let open_view = value_view.clone();
        let popup = div()
            .w(px(256.))
            .max_h(px(362.))
            .py(px(4.))
            .border_1()
            .border_color(ink)
            .bg(paper)
            .text_color(ink)
            .when(!dark, |style| {
                style.shadow(vec![gpui::BoxShadow::new(
                    px(4.),
                    px(4.),
                    rgba(0x0000001f).into(),
                )])
            });
        let mut autocomplete = Autocomplete::new("tag-autocomplete", self.value.clone(), self.open)
            .input(
                Input::new("tag-input", self.value.clone())
                    .accessibility_label("Search tags")
                    .placeholder("e.g. feature")
                    .placeholder_color(muted)
                    .w(px(256.))
                    .h(px(32.))
                    .px(px(8.))
                    .border_1()
                    .border_color(ink)
                    .bg(paper)
                    .text_color(ink)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::NORMAL)
                    .focus(move |style| {
                        style
                            .outline_width(px(2.))
                            .outline_offset(px(-1.))
                            .outline_color(ink)
                    }),
            )
            .side_offset(px(4.))
            .content(popup)
            .on_value_change(move |value, _, _, cx| {
                let _ = value_view.update(cx, |view, cx| {
                    view.value = value.clone();
                    cx.notify();
                });
            })
            .on_open_change(move |open, _, _, cx| {
                let _ = open_view.update(cx, |view, cx| {
                    view.open = open;
                    cx.notify();
                });
            });
        for (id, label) in [
            ("t1", "feature"),
            ("t2", "fix"),
            ("t3", "bug"),
            ("t4", "docs"),
            ("t5", "internal"),
            ("t6", "mobile"),
            ("c-accordion", "component: accordion"),
            ("c-alert-dialog", "component: alert dialog"),
            ("c-autocomplete", "component: autocomplete"),
            ("c-avatar", "component: avatar"),
            ("c-checkbox", "component: checkbox"),
            ("c-checkbox-group", "component: checkbox group"),
            ("c-collapsible", "component: collapsible"),
            ("c-combobox", "component: combobox"),
            ("c-context-menu", "component: context menu"),
            ("c-dialog", "component: dialog"),
            ("c-field", "component: field"),
            ("c-fieldset", "component: fieldset"),
            ("c-filterable-menu", "component: filterable menu"),
            ("c-form", "component: form"),
            ("c-input", "component: input"),
            ("c-menu", "component: menu"),
            ("c-menubar", "component: menubar"),
            ("c-meter", "component: meter"),
            ("c-navigation-menu", "component: navigation menu"),
            ("c-number-field", "component: number field"),
            ("c-popover", "component: popover"),
            ("c-preview-card", "component: preview card"),
            ("c-progress", "component: progress"),
            ("c-radio", "component: radio"),
            ("c-scroll-area", "component: scroll area"),
            ("c-select", "component: select"),
            ("c-separator", "component: separator"),
            ("c-slider", "component: slider"),
            ("c-switch", "component: switch"),
            ("c-tabs", "component: tabs"),
            ("c-toast", "component: toast"),
            ("c-toggle", "component: toggle"),
            ("c-toggle-group", "component: toggle group"),
            ("c-toolbar", "component: toolbar"),
            ("c-tooltip", "component: tooltip"),
        ] {
            autocomplete = autocomplete.item(
                AutocompleteItem::new(id, label)
                    .content(div().child(label))
                    .state_style(move |state| row(state, ink, paper)),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(ink)
                    .child("Search tags"),
            )
            .child(autocomplete)
    }
}
