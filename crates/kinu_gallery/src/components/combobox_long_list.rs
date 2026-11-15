use crate::ui::combobox::{ComboboxStyle, combobox};
use crate::ui::icon::IconName;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};
use kinu_ui::{ComboboxItem, Selection};

pub struct ComboboxLongListPreview {
    selected: Selection<String>,
    query: SharedString,
    open: bool,
}
impl ComboboxLongListPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            selected: Selection::Single(None),
            query: "".into(),
            open: false,
        }
    }
}
impl Render for ComboboxLongListPreview {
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
        let style = ComboboxStyle::current(cx).icon(IconName::Globe);
        combobox(
            "framework",
            self.selected.clone(),
            self.query.clone(),
            self.open,
            style,
            window,
            cx,
        )
        .w(px(280.))
        .placeholder("Search timezones…")
        .empty("No timezone matches.")
        .items(
            [
                "(UTC−12) Baker Island",
                "(UTC−10) Honolulu",
                "(UTC−9) Anchorage",
                "(UTC−8) Los Angeles",
                "(UTC−7) Denver",
                "(UTC−6) Mexico City",
                "(UTC−5) New York",
                "(UTC−4) Santiago",
                "(UTC−3) São Paulo",
                "(UTC−2) South Georgia",
                "(UTC−1) Azores",
                "(UTC+0) London",
                "(UTC+1) Paris",
                "(UTC+2) Cairo",
                "(UTC+3) Moscow",
                "(UTC+4) Dubai",
                "(UTC+5) Karachi",
                "(UTC+5:30) Mumbai",
                "(UTC+6) Dhaka",
                "(UTC+7) Bangkok",
                "(UTC+8) Singapore",
                "(UTC+9) Tokyo",
                "(UTC+10) Sydney",
                "(UTC+11) Nouméa",
                "(UTC+12) Auckland",
            ]
            .map(|label| ComboboxItem::new(label, label.to_string(), label)),
        )
        .on_query_change(move |value, _, window, cx| query(value, window, cx))
        .on_selection_change(move |value, _, window, cx| selected(value, window, cx))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
