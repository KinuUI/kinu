use crate::ui::combobox::{ComboboxStyle, combobox};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{ComboboxItem, Selection};
pub struct FlowComboboxAnatomy;
impl FlowComboboxAnatomy {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowComboboxAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        combobox(
            "framework",
            Selection::Single(None::<String>),
            "",
            false,
            ComboboxStyle::current(cx),
            window,
            cx,
        )
        .placeholder("Select a framework…")
        .item(ComboboxItem::new("react", "React".to_string(), "React"))
    }
}
