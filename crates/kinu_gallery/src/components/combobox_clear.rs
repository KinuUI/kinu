use crate::ui::combobox::{ComboboxStyle, combobox};
use gpui::{Context, IntoElement, Render, SharedString, Window};
use kinu_ui::{ComboboxItem, Selection};

pub struct ComboboxClearPreview {
    selected: Selection<String>,
    query: SharedString,
    open: bool,
}
impl ComboboxClearPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            selected: Selection::Single(None),
            query: "".into(),
            open: false,
        }
    }
}
impl Render for ComboboxClearPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = cx.listener(|this, value: &SharedString, _, cx| {
            this.query = value.clone();
            cx.notify();
        });
        let selected = cx.listener(|this, value: &Selection<String>, _, cx| {
            this.selected = value.clone();
            cx.notify();
        });
        let open = cx.listener(|this, value: &bool, _, cx| {
            this.open = *value;
            cx.notify();
        });
        let style = ComboboxStyle::current(cx);
        combobox(
            "framework",
            self.selected.clone(),
            self.query.clone(),
            self.open,
            style,
            window,
            cx,
        )
        .show_clear(true)
        .placeholder("Select a framework…")
        .empty("No framework found.")
        .items(
            [
                ("next", "Next.js"),
                ("sveltekit", "SvelteKit"),
                ("nuxt", "Nuxt"),
                ("remix", "Remix"),
                ("astro", "Astro"),
                ("solid", "SolidStart"),
                ("qwik", "Qwik City"),
            ]
            .map(|(value, label)| ComboboxItem::new(value, value.to_string(), label)),
        )
        .on_query_change(move |value, _, window, cx| query(value, window, cx))
        .on_selection_change(move |value, _, window, cx| selected(value, window, cx))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
