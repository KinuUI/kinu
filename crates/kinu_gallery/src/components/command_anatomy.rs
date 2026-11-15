use crate::ui::command::{CommandStyle, command, command_item};
use crate::ui::utils::presentation::SurfaceLevel;
use crate::ui::icon::IconName;
use gpui::{Context, ElementId, IntoElement, Render, SharedString, Window};

pub struct FlowCommandAnatomy {
    query: SharedString,
}
impl FlowCommandAnatomy {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { query: "".into() }
    }
}
impl Render for FlowCommandAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = CommandStyle::current(SurfaceLevel::current(window).elevated(2), cx);
        let mut menu = command(
            "command-menu",
            self.query.clone(),
            style.clone(),
            window,
            cx,
        )
        .placeholder("Type a command or search…")
        .empty("No results.")
        .on_query_change(cx.listener(|this, query: &SharedString, _, cx| {
            this.query = query.clone();
            cx.notify();
        }));
        for (id, label, icon, group, disabled, description) in [
            ("new-file", "New file", IconName::Plus, "Actions", false, ""),
            (
                "search",
                "Search everywhere",
                IconName::Search,
                "Actions",
                false,
                "",
            ),
        ] {
            let mut item = command_item(
                ElementId::Name(id.into()),
                SharedString::from(id),
                label,
                icon,
                style.clone(),
            )
            .group(group)
            .disabled(disabled);
            if !description.is_empty() {
                item = item.description(description);
            }
            menu = menu.item(item);
        }
        menu
    }
}
