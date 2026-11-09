use gpui::{
    Context, Div, FontWeight, Hsla, IntoElement, Oklcha, Render, SharedString, StyleRefinement,
    Window, div, hsla, prelude::*, px, svg,
};
use kinu_ui::{ColorScheme, Combobox, ComboboxItem, ComboboxItemState, Input, Selection};

const CHECK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor"><path d="m2.5 8.5 4 4 7-9"/></svg>"#;

pub struct MultipleCombobox {
    selection: Selection<&'static str>,
    query: SharedString,
    open: bool,
}
impl MultipleCombobox {
    pub fn new() -> Self {
        Self {
            selection: Selection::Multiple(Vec::new()),
            query: "".into(),
            open: false,
        }
    }
}
fn neutral(lightness: f64) -> Hsla {
    Oklcha::new(lightness, 0., 0., 1.).into()
}
fn row(state: ComboboxItemState, foreground: Hsla, background: Hsla) -> StyleRefinement {
    let mut style = div()
        .px(px(8.))
        .py(px(8.))
        .flex_none()
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(if state.highlighted {
            foreground
        } else {
            background
        })
        .text_color(if state.highlighted {
            background
        } else {
            foreground
        });
    style.style().clone()
}
fn row_contents(state: ComboboxItemState, label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .when(state.selected, |slot| {
                    slot.child(svg().data(CHECK.as_bytes()).size(px(16.)))
                }),
        )
        .child(label)
}
impl Render for MultipleCombobox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground = neutral(if dark { 1. } else { 0.145 });
        let background = neutral(if dark { 0.145 } else { 1. });
        let placeholder = neutral(if dark { 0.708 } else { 0.556 });
        let query_view = cx.entity().downgrade();
        let selection_view = query_view.clone();
        let open_view = query_view.clone();
        let input = Input::new("languages-input", self.query.clone())
            .accessibility_label("Programming languages")
            .placeholder("e.g. TypeScript")
            .placeholder_color(placeholder)
            .w(px(352.))
            .h(px(32.))
            .px(px(8.))
            .py(px(4.))
            .border_1()
            .border_color(foreground)
            .bg(background)
            .text_color(foreground)
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(FontWeight::NORMAL)
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(-1.))
                    .outline_color(foreground)
            });
        let panel = div()
            .w(px(352.))
            .max_h(px(392.))
            .py(px(4.))
            .border_1()
            .border_color(foreground)
            .bg(background)
            .text_color(foreground)
            .when(!dark, |panel| {
                panel.shadow(vec![gpui::BoxShadow::new(
                    px(4.),
                    px(4.),
                    hsla(0., 0., 0., 0.12),
                )])
            });
        let mut combobox = Combobox::new_selection(
            "languages-combobox",
            self.selection.clone(),
            self.query.clone(),
            self.open,
        )
        .input(input)
        .content(panel)
        .side_offset(px(4.))
        .on_query_change(move |query, _, _, cx| {
            let _ = query_view.update(cx, |view, cx| {
                view.query = query.clone();
                cx.notify();
            });
        })
        .on_selection_change(move |selection, _, _, cx| {
            let _ = selection_view.update(cx, |view, cx| {
                view.selection = selection.clone();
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
            ("js", "JavaScript"),
            ("ts", "TypeScript"),
            ("py", "Python"),
            ("java", "Java"),
            ("cpp", "C++"),
            ("cs", "C#"),
            ("php", "PHP"),
            ("ruby", "Ruby"),
            ("go", "Go"),
            ("rust", "Rust"),
            ("swift", "Swift"),
        ] {
            combobox = combobox.item(
                ComboboxItem::new(id, id, label)
                    .content_with_state(move |state| row_contents(state, label))
                    .state_style(move |state| row(state, foreground, background)),
            );
        }
        div()
            .max_w(px(448.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .text_color(foreground)
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .child("Programming languages"),
            )
            .child(combobox)
    }
}
