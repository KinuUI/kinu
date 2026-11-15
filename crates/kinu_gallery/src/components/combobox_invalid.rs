use crate::ui::combobox::{ComboboxStyle, combobox};
use crate::ui::utils::presentation::{ThemeScheme, TextRole, ComponentTheme};
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use kinu_ui::{ColorScheme, ComboboxItem, Selection};

pub struct ComboboxInvalidPreview {
    selected: Selection<String>,
    query: SharedString,
    open: bool,
}
impl ComboboxInvalidPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            selected: Selection::Single(None),
            query: "".into(),
            open: false,
        }
    }
}
impl Render for ComboboxInvalidPreview {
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
        let tokens = ComponentTheme::current(cx);
        let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        let error = "Pick a framework to continue.";
        let style = ComboboxStyle::new(tokens.clone());
        let control = combobox(
            "framework",
            self.selected.clone(),
            self.query.clone(),
            self.open,
            style,
            window,
            cx,
        )
        .invalid(true)
        .accessibility_description(error)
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
        .on_open_change(move |value, _, window, cx| open(&value, window, cx));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .max_w_full()
            .font_family(tokens.typography.family.clone())
            .font_weight(tokens.typography.normal.weight)
            .font_variations(tokens.typography.normal.variations())
            .child(control.max_w_full())
            .child(
                div()
                    .pl(px(12.))
                    .text_size(px(caption.size))
                    .line_height(px(caption.line_height))
                    .text_color(gpui::Hsla::from((tokens.extras(scheme)).destructive))
                    .child(error),
            )
    }
}
