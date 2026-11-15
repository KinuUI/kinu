use gpui::{
    Context, FontWeight, Hsla, IntoElement, Render, SharedString, StyleRefinement, Window, div,
    prelude::*, px, rgb,
};
use kinu_ui::{ColorScheme, Combobox, ComboboxItem, ComboboxItemState, Input};
pub struct BasicCombobox {
    selected: Option<&'static str>,
    query: SharedString,
    open: bool,
}
impl BasicCombobox {
    pub fn new() -> Self {
        Self {
            selected: None,
            query: "".into(),
            open: false,
        }
    }
}
fn row(state: ComboboxItemState, ink: Hsla, paper: Hsla) -> StyleRefinement {
    let mut style = div()
        .px(px(8.))
        .py(px(8.))
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(if state.highlighted { ink } else { paper })
        .text_color(if state.highlighted { paper } else { ink });
    style.style().clone()
}
impl Render for BasicCombobox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x171717 }).into();
        let paper: Hsla = rgb(if dark { 0x171717 } else { 0xffffff }).into();
        let query_view = cx.entity().downgrade();
        let value_view = query_view.clone();
        let open_view = query_view.clone();
        let mut combo = Combobox::new(
            "fruit-combobox",
            self.selected,
            self.query.clone(),
            self.open,
        )
        .input(
            Input::new("fruit-input", self.query.clone())
                .accessibility_label("Choose a fruit")
                .placeholder("e.g. Apple")
                .w(px(224.))
                .h(px(32.))
                .px(px(8.))
                .border_1()
                .border_color(ink)
                .bg(paper)
                .text_color(ink)
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(FontWeight::NORMAL),
        )
        .side_offset(px(4.))
        .content(
            div()
                .w(px(224.))
                .py(px(4.))
                .border_1()
                .border_color(ink)
                .bg(paper)
                .text_color(ink),
        )
        .on_query_change(move |query, _, _, cx| {
            let _ = query_view.update(cx, |view, cx| {
                view.query = query.clone();
                cx.notify();
            });
        })
        .on_value_change(move |value, _, _, cx| {
            let _ = value_view.update(cx, |view, cx| {
                view.selected = *value;
                cx.notify();
            });
        })
        .on_open_change(move |open, _, _, cx| {
            let _ = open_view.update(cx, |view, cx| {
                view.open = open;
                cx.notify();
            });
        });
        for label in [
            "Apple",
            "Banana",
            "Blueberry",
            "Grapes",
            "Pineapple",
            "Strawberry",
        ] {
            combo = combo.item(
                ComboboxItem::new(label, label, label)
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
                    .child("Choose a fruit"),
            )
            .child(combo)
    }
}
