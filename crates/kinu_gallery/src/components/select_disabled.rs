use crate::ui::select::{SelectStyle, select};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{SelectItem, Selection};

pub struct SelectDisabledPreview {
    value: Selection<&'static str>,
    open: bool,
}
impl SelectDisabledPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: Selection::Single(None),
            open: false,
        }
    }
}
impl Render for SelectDisabledPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        let style = SelectStyle::current(cx);
        let disabled = select(
            "disabled-select",
            Selection::Single(None::<&'static str>),
            false,
            style.clone(),
            window,
            cx,
        )
        .disabled(true)
        .placeholder("Disabled")
        .accessibility_label("Disabled choice")
        .item(SelectItem::new("option", "a", "Option A"));
        let available = select(
            "available-options",
            self.value.clone(),
            self.open,
            style.clone(),
            window,
            cx,
        )
        .placeholder("Some disabled…")
        .accessibility_label("Available choices")
        .item(SelectItem::new("first", "a", "Available"))
        .item(SelectItem::new("unavailable", "b", "Unavailable").disabled(true))
        .item(SelectItem::new("last", "c", "Available"))
        .on_open_change(move |next, _, window, cx| open(&next, window, cx))
        .on_value_change(move |next, _, window, cx| change(next, window, cx));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .child(disabled)
            .child(available)
    }
}
