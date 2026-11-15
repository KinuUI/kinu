use crate::ui::table::table;
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{TableColumn, TableRow};

pub struct TablePreview;
impl TablePreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for TablePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        table("members", window, cx)
            .accessibility_label("Members")
            .columns([
                TableColumn::new("name", "Name"),
                TableColumn::new("role", "Role"),
                TableColumn::new("status", "Status"),
            ])
            .rows([
                TableRow::new("alice", ["Alice", "Engineer", "Active"]),
                TableRow::new("bob", ["Bob", "Designer", "Away"]),
                TableRow::new("carol", ["Carol", "Manager", "Active"]),
            ])
    }
}
