use crate::ui::select::{SelectStyle, select, select_error};
use gpui::{Context, IntoElement, Render, Styled, Window, px};
use kinu_ui::{Field, SelectItem, Selection};

pub struct SelectErrorPreview {
    value: Selection<&'static str>,
    open: bool,
}
impl SelectErrorPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: Selection::Single(None),
            open: false,
        }
    }
}
impl Render for SelectErrorPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        let control = select(
            "role",
            self.value.clone(),
            self.open,
            SelectStyle::current(cx),
            window,
            cx,
        )
        .invalid(true)
        .placeholder("Select a role…")
        .accessibility_label("Role")
        .item(SelectItem::new("admin", "admin", "Admin"))
        .item(SelectItem::new("editor", "editor", "Editor"))
        .item(SelectItem::new("viewer", "viewer", "Viewer"))
        .on_open_change(move |next, _, window, cx| open(&next, window, cx))
        .on_value_change(move |next, _, window, cx| change(next, window, cx));
        Field::new("role-field", control)
            .invalid(true)
            .flex()
            .flex_col()
            .gap(px(4.))
            .error(select_error(
                "Please select a role to continue.",
                window,
                cx,
            ))
    }
}
