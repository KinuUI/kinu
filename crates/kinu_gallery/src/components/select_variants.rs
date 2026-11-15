use crate::ui::utils::presentation::ComponentTheme;
use crate::ui::select::{SelectStyle, SelectVariant, select};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{SelectItem, Selection};

pub struct SelectVariantsPreview {
    bordered: Selection<&'static str>,
    borderless: Selection<&'static str>,
    bordered_open: bool,
    borderless_open: bool,
}
impl SelectVariantsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            bordered: Selection::Single(None),
            borderless: Selection::Single(None),
            bordered_open: false,
            borderless_open: false,
        }
    }
}
impl Render for SelectVariantsPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bordered_open = cx.listener(|this, open: &bool, _, cx| {
            this.bordered_open = *open;
            cx.notify();
        });
        let borderless_open = cx.listener(|this, open: &bool, _, cx| {
            this.borderless_open = *open;
            cx.notify();
        });
        let bordered_change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.bordered = value.clone();
            cx.notify();
        });
        let borderless_change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.borderless = value.clone();
            cx.notify();
        });
        let tokens = ComponentTheme::current(cx);
        let bordered = select(
            "bordered-fruit",
            self.bordered.clone(),
            self.bordered_open,
            SelectStyle::new(tokens.clone()),
            window,
            cx,
        )
        .placeholder("Bordered")
        .accessibility_label("Bordered fruit")
        .item(SelectItem::new("apple", "apple", "Apple"))
        .item(SelectItem::new("banana", "banana", "Banana"))
        .item(SelectItem::new("cherry", "cherry", "Cherry"))
        .on_open_change(move |next, _, window, cx| bordered_open(&next, window, cx))
        .on_value_change(move |next, _, window, cx| bordered_change(next, window, cx));
        let mut style = SelectStyle::new(tokens.clone());
        style.variant = SelectVariant::Borderless;
        let borderless = select(
            "borderless-fruit",
            self.borderless.clone(),
            self.borderless_open,
            style.clone(),
            window,
            cx,
        )
        .placeholder("Borderless")
        .accessibility_label("Borderless fruit")
        .item(SelectItem::new("apple", "apple", "Apple"))
        .item(SelectItem::new("banana", "banana", "Banana"))
        .item(SelectItem::new("cherry", "cherry", "Cherry"))
        .on_open_change(move |next, _, window, cx| borderless_open(&next, window, cx))
        .on_value_change(move |next, _, window, cx| borderless_change(next, window, cx));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .child(bordered)
            .child(borderless)
    }
}
