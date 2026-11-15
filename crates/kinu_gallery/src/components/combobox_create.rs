use crate::ui::combobox::{ComboboxStyle, combobox};
use crate::ui::utils::presentation::{ThemeScheme, TextRole, ComponentTheme};
use gpui::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};
use kinu_ui::{ColorScheme, ComboboxItem, Selection};

pub struct ComboboxCreatePreview {
    items: Vec<(String, String)>,
    error: Option<SharedString>,
    selected: Selection<String>,
    query: SharedString,
    open: bool,
}
impl ComboboxCreatePreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            items: [
                ("accordion", "Accordion"),
                ("badge", "Badge"),
                ("button", "Button"),
                ("card", "Card"),
                ("checkbox-group", "CheckboxGroup"),
                ("color-picker", "ColorPicker"),
                ("combobox", "Combobox"),
                ("dialog", "Dialog"),
                ("dropdown", "Dropdown"),
                ("input-group", "InputGroup"),
                ("radio-group", "RadioGroup"),
                ("select", "Select"),
                ("sidebar", "Sidebar"),
                ("slider", "Slider"),
                ("switch", "Switch"),
                ("table", "Table"),
                ("tabs", "Tabs"),
            ]
            .map(|(value, label)| (value.to_string(), label.to_string()))
            .to_vec(),
            error: None,
            selected: Selection::Multiple(vec!["button".to_string(), "combobox".to_string()]),
            query: "".into(),
            open: false,
        }
    }
}
impl Render for ComboboxCreatePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = cx.listener(|this, value: &SharedString, _, cx| {
            this.query = value.clone();
            this.error = None;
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
        let owner = cx.entity().downgrade();
        let tokens = ComponentTheme::current(cx);
        let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        let style = ComboboxStyle::new(tokens.clone());
        let control =
            combobox(
                "components",
                self.selected.clone(),
                self.query.clone(),
                self.open,
                style,
                window,
                cx,
            )
            .w(px(360.))
            .max_w_full()
            .accessibility_label("Components")
            .invalid(self.error.is_some())
            .when_some(self.error.clone(), |control, error| {
                control.accessibility_description(error)
            })
            .placeholder("Add components…")
            .empty("No component found.")
            .items(self.items.iter().map(|(value, label)| {
                ComboboxItem::new(value.clone(), value.clone(), label.clone())
            }))
            .on_create(move |query, _, cx| {
                owner
                    .upgrade()
                    .expect("Mounted components view")
                    .update(cx, |this, cx| {
                        let value = query
                            .to_lowercase()
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join("-");
                        let label = query.to_string();
                        if this.items.iter().any(|(existing, _)| existing == &value) {
                            this.error = Some("A component with this key already exists.".into());
                            cx.notify();
                            return None;
                        }
                        this.items.push((value.clone(), label.clone()));
                        cx.notify();
                        Some(ComboboxItem::new(value.clone(), value, label))
                    })
            })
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
            .child(control)
            .when_some(self.error.clone(), |view, error| {
                view.child(
                    div()
                        .pl(px(12.))
                        .text_size(px(caption.size))
                        .line_height(px(caption.line_height))
                        .text_color(gpui::Hsla::from((tokens.extras(scheme)).destructive))
                        .child(error),
                )
            })
    }
}
