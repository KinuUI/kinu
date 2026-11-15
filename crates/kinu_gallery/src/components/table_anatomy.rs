use crate::ui::table::table;
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{TableColumn, TableRow};

pub struct FlowTableAnatomy;
impl FlowTableAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowTableAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        table("members", window, cx)
            .accessibility_label("Members")
            .columns([
                TableColumn::new("name", "Name"),
                TableColumn::new("role", "Role"),
            ])
            .rows([TableRow::new("alice", ["Alice", "Engineer"])])
    }
}
