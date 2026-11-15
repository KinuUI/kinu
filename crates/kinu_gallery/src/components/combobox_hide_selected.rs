use crate::ui::combobox::{ComboboxStyle, combobox};
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};
use kinu_ui::{ComboboxEmptyReason, ComboboxItem, Selection};

pub struct ComboboxHideSelectedPreview {
    selected: Selection<String>,
    query: SharedString,
    open: bool,
}
impl ComboboxHideSelectedPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            selected: Selection::Multiple(vec!["button".to_string(), "combobox".to_string()]),
            query: "".into(),
            open: false,
        }
    }
}
impl Render for ComboboxHideSelectedPreview {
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
        .placeholder("Add components…")
        .hide_selected(true)
        .map_parts_presentation(|parts| {
            parts.empty(|reason| {
                match reason {
                    ComboboxEmptyReason::AllSelected => "Every component is added.",
                    ComboboxEmptyReason::NoMatches => "No component found.",
                }
                .into_any_element()
            })
        })
        .items(
            [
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
            .map(|(value, label)| ComboboxItem::new(value, value.to_string(), label)),
        )
        .on_query_change(move |value, _, window, cx| query(value, window, cx))
        .on_selection_change(move |value, _, window, cx| selected(value, window, cx))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
