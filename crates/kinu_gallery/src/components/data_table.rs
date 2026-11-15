use crate::ui::data_table::data_table;
use gpui::{Context, IntoElement, Render, Window, px};
use kinu_ui::{ScrollFade, TableColumn, TableRow};

pub struct DataTablePreview;
impl DataTablePreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for DataTablePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        data_table(
            "members",
            10_000,
            |index, _, _| {
                let name = format!("Member {:05}", index + 1);
                let role = ["Engineer", "Designer", "Manager"][index % 3];
                let status = if index % 3 == 1 { "Away" } else { "Active" };
                TableRow::new(
                    format!("member-{index}"),
                    [name, role.into(), status.into()],
                )
            },
            window,
            cx,
        )
        .accessibility_label("Members")
        .columns([
            TableColumn::new("name", "Name").flex(2.),
            TableColumn::new("role", "Role").flex(2.),
            TableColumn::new("status", "Status").flex(1.),
        ])
        .selected(["member-2", "member-3"])
        .viewport_height(px(296.))
        .scroll_fade(ScrollFade::new(gpui::Axis::Vertical, px(48.)))
    }
}
