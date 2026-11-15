use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::table::{table, table_empty};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::TableColumn;

pub struct TableEmptyPreview;
impl TableEmptyPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for TableEmptyPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        table("members", window, cx)
            .accessibility_label("Members")
            .columns([
                TableColumn::new("name", "Name"),
                TableColumn::new("role", "Role"),
                TableColumn::new("status", "Status"),
            ])
            .empty(table_empty(
                "No members yet",
                "People you invite show up here.",
                Button::new("invite")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Compact)
                    .label("Invite people"),
                window,
                cx,
            ))
    }
}
