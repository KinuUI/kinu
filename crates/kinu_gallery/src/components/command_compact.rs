use crate::ui::command::{CommandStyle, command, command_item};
use crate::ui::utils::presentation::{ControlSize, SurfaceLevel, ComponentTheme};
use crate::ui::icon::IconName;
use gpui::{Context, ElementId, IntoElement, Render, SharedString, Window};

pub struct CommandCompactPreview {
    query: SharedString,
}
impl CommandCompactPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { query: "".into() }
    }
}
impl Render for CommandCompactPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        let style = CommandStyle::new(tokens, SurfaceLevel::current(window).elevated(2));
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
            (
                "theme",
                "Toggle dark mode",
                IconName::Moon,
                "Actions",
                false,
                "",
            ),
            (
                "copy-link",
                "Copy link",
                IconName::Link,
                "Actions",
                false,
                "",
            ),
            (
                "invite",
                "Invite people",
                IconName::Users,
                "Actions",
                false,
                "",
            ),
            (
                "export",
                "Export as PDF",
                IconName::Image,
                "Actions",
                true,
                "",
            ),
            ("home", "Home", IconName::Home, "Go to", false, ""),
            ("inbox", "Inbox", IconName::Inbox, "Go to", false, ""),
            (
                "calendar",
                "Calendar",
                IconName::Calendar,
                "Go to",
                false,
                "",
            ),
            ("starred", "Starred", IconName::Star, "Go to", false, ""),
            ("recent", "Recent", IconName::Clock, "Go to", false, ""),
            (
                "settings",
                "Settings",
                IconName::Settings,
                "Go to",
                false,
                "",
            ),
            (
                "docs",
                "Documentation",
                IconName::SquareLibrary,
                "Help",
                false,
                "",
            ),
            (
                "whats-new",
                "What's new",
                IconName::Rocket,
                "Help",
                false,
                "",
            ),
            (
                "support",
                "Contact support",
                IconName::MessageCircle,
                "Help",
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
