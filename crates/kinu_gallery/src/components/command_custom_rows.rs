use crate::ui::command::{CommandStyle, command, command_item_with_content};
use crate::ui::utils::presentation::{CapTrimmed, ThemeScheme, SurfaceLevel, ComponentTheme};
use crate::ui::icon::IconName;
use gpui::{
    Context, ElementId, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};

pub struct CommandCustomRowsPreview {
    query: SharedString,
}
impl CommandCustomRowsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { query: "".into() }
    }
}
impl Render for CommandCustomRowsPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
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
            let row_tokens = style.tokens.clone();
            let mut item = command_item_with_content(
                ElementId::Name(id.into()),
                SharedString::from(id),
                label,
                icon,
                style.clone(),
                move |facts, window, cx| {
                    let scheme = if kinu_ui::ColorScheme::current(window, cx)
                        == kinu_ui::ColorScheme::Dark
                    {
                        ThemeScheme::Dark
                    } else {
                        ThemeScheme::Light
                    };
                    div()
                        .flex()
                        .min_w(px(0.))
                        .flex_1()
                        .items_baseline()
                        .gap(px(8.))
                        .child(div().min_w(px(0.)).py(px(4.)).my(px(-4.)).truncate().child(
                            CapTrimmed::new(facts.label.clone(), div().child(facts.label.clone())),
                        ))
                        .children(facts.group.iter().map(|group| {
                            div()
                                .min_w(px(0.))
                                .py(px(4.))
                                .my(px(-4.))
                                .truncate()
                                .text_color(gpui::Hsla::from((row_tokens.extras(scheme)).muted_foreground))
                                .child(CapTrimmed::new(group.clone(), div().child(group.clone())))
                        }))
                        .into_any_element()
                },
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
