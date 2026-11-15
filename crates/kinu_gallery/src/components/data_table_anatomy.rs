use crate::ui::data_table::data_table;
use gpui::{Context, IntoElement, Render, Window, px};
use kinu_ui::{TableColumn, TableRow};

pub struct FlowDataTableAnatomy;
impl FlowDataTableAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowDataTableAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        data_table(
            "members",
            1_000,
            |index, _, _| TableRow::new(format!("member-{index}"), [format!("Member {}", index + 1)]),
            window,
            cx,
        )
        .accessibility_label("Members")
        .columns([TableColumn::new("name", "Name").flex(1.)])
        .viewport_height(px(240.))
    }
}
