use crate::ui::select::{SelectStyle, select};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{SelectItem, Selection};

pub struct FlowSelectAnatomy {
    value: Selection<&'static str>,
    open: bool,
}
impl FlowSelectAnatomy {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: Selection::Single(None),
            open: false,
        }
    }
}
impl Render for FlowSelectAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        select(
            "fruit",
            self.value.clone(),
            self.open,
            SelectStyle::current(cx),
            window,
            cx,
        )
        .placeholder("Select a fruit…")
        .accessibility_label("Fruit")
        .item(SelectItem::new("apple", "apple", "Apple"))
        .item(SelectItem::new("banana", "banana", "Banana"))
        .item(SelectItem::new("cherry", "cherry", "Cherry"))
        .item(SelectItem::new("mango", "mango", "Mango"))
        .on_open_change(move |next, _, window, cx| open(&next, window, cx))
        .on_value_change(move |next, _, window, cx| change(next, window, cx))
    }
}
