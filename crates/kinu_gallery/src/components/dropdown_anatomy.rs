use crate::ui::button::Button;
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_menu};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::MenuItem;

pub struct FlowDropdownAnatomy {
    open: bool,
}
impl FlowDropdownAnatomy {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { open: false }
    }
}
impl Render for FlowDropdownAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        dropdown_menu(
            "actions",
            self.open,
            Button::new("trigger").label("Actions"),
            DropdownStyle::current(cx),
            window,
            cx,
        )
        .item(MenuItem::new("copy", (), "Copy"))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
