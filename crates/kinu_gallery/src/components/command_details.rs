use crate::ui::command::{CommandStyle, command, command_item};
use crate::ui::utils::presentation::SurfaceLevel;
use crate::ui::icon::IconName;
use gpui::{Context, ElementId, IntoElement, Render, SharedString, Window};

pub struct CommandDetailsPreview {
    query: SharedString,
}
impl CommandDetailsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { query: "".into() }
    }
}
impl Render for CommandDetailsPreview {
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
            (
                "new-file",
                "New file",
                IconName::Plus,
                "Actions",
                false,
                "Blank document",
            ),
            (
                "search",
                "Search everywhere",
                IconName::Search,
                "Actions",
                false,
                "Files, people, messages",
            ),
            (
                "theme",
                "Toggle dark mode",
                IconName::Moon,
                "Actions",
                false,
                "System, light, or dark",
            ),
            (
                "copy-link",
                "Copy link",
                IconName::Link,
                "Actions",
                false,
                "To this page",
            ),
            (
                "invite",
                "Invite people",
                IconName::Users,
                "Actions",
                false,
                "Send an email invite",
            ),
            (
                "export",
                "Export as PDF",
                IconName::Image,
                "Actions",
                true,
                "Pro plan",
            ),
            ("home", "Home", IconName::Home, "Go to", false, ""),
            (
                "inbox",
                "Inbox",
                IconName::Inbox,
                "Go to",
                false,
                "3 unread",
            ),
            (
                "calendar",
                "Calendar",
                IconName::Calendar,
                "Go to",
                false,
                "Today",
            ),
            ("starred", "Starred", IconName::Star, "Go to", false, ""),
            (
                "recent",
                "Recent",
                IconName::Clock,
                "Go to",
                false,
                "Last 7 days",
            ),
            (
                "settings",
                "Settings",
                IconName::Settings,
                "Go to",
                false,
                "Account and workspace",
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
                "Release notes",
            ),
            (
                "support",
                "Contact support",
                IconName::MessageCircle,
                "Help",
                false,
                "Reply within a day",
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
            item = match id {
                "new-file" => item.shortcut("mod+n"),
                "search" => item.shortcut("mod+shift+f"),
                "theme" => item.shortcut("mod+shift+l"),
                "copy-link" => item
                    .shortcut("mod+shift+c")
                    .keywords(vec!["clipboard".into()]),
                "settings" => item.shortcut("mod+,"),
                _ => item,
            };
            menu = menu.item(item);
        }
        menu
    }
}
