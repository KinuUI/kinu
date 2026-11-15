use crate::ui::command::{CommandFooter, CommandStyle, command, command_item};
use crate::ui::utils::presentation::SurfaceLevel;
use crate::ui::icon::IconName;
use gpui::{Context, ElementId, IntoElement, Render, SharedString, Window};

pub struct CommandFooterPreview {
    query: SharedString,
    tab: ElementId,
}
impl CommandFooterPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            query: "".into(),
            tab: "all".into(),
        }
    }
}
impl Render for CommandFooterPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut style = CommandStyle::current(SurfaceLevel::current(window).elevated(2), cx);
        style.footer = Some(CommandFooter::Default);
        let tabs = kinu_ui::CommandTabs::new(self.tab.clone())
            .item(kinu_ui::CommandTab::new("all", "All"))
            .item(kinu_ui::CommandTab::new("Actions", "Actions"))
            .item(kinu_ui::CommandTab::new("Go to", "Go to"))
            .item(kinu_ui::CommandTab::new("Help", "Help"))
            .on_change(cx.listener(|this, tab: &ElementId, _, cx| {
                this.tab = tab.clone();
                cx.notify();
            }));
        let mut menu = command(
            "command-menu",
            self.query.clone(),
            style.clone(),
            window,
            cx,
        )
        .tabs(tabs)
        .suggestions(kinu_ui::CommandSuggestions::new(
            vec!["calendar".into(), "new-file".into(), "settings".into()],
            "Suggestions",
        ))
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
                "new-file" => item
                    .shortcut("mod+n")
                    .keywords(vec!["create".into(), "document".into()]),
                "search" => item.shortcut("mod+shift+f").keywords(vec!["find".into()]),
                "theme" => item
                    .shortcut("mod+shift+l")
                    .keywords(vec!["appearance".into(), "theme".into()]),
                "copy-link" => item
                    .shortcut("mod+shift+c")
                    .keywords(vec!["share".into(), "url".into()]),
                "invite" => item.keywords(vec!["team".into(), "member".into()]),
                "export" => item.keywords(vec!["download".into()]),
                "inbox" => item.keywords(vec!["mail".into(), "notifications".into()]),
                "calendar" => item.keywords(vec!["events".into(), "schedule".into()]),
                "starred" => item.keywords(vec!["favorites".into()]),
                "recent" => item.keywords(vec!["history".into()]),
                "settings" => item.shortcut("mod+,").keywords(vec!["preferences".into()]),
                "docs" => item.keywords(vec!["help".into(), "guide".into()]),
                "whats-new" => item.keywords(vec!["changelog".into(), "updates".into()]),
                "support" => item.keywords(vec!["help".into(), "chat".into()]),
                _ => item,
            };
            if group == "Go to" {
                item = item.action_label(format!("Go to {label}"));
            }
            menu = menu.item(item);
        }
        menu
    }
}
