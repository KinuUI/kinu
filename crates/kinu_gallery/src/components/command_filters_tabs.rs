use crate::ui::command::{CommandStyle, command, command_filters, command_item};
use crate::ui::utils::presentation::{ControlSize, SurfaceLevel, ComponentTheme};
use crate::ui::icon::IconName;
use crate::ui::select::{SelectStyle, SelectVariant, select};
use gpui::{
    Context, ElementId, IntoElement, Render, SharedString, StyleRefinement, Styled, Window, px,
};
use kinu_ui::{SelectItem, Selection};

pub struct CommandFiltersTabsPreview {
    query: SharedString,
    kind: &'static str,
    sort: &'static str,
    tab: ElementId,
    kind_open: bool,
    sort_open: bool,
}
impl CommandFiltersTabsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            query: "".into(),
            kind: "all",
            sort: "default",
            tab: "all".into(),
            kind_open: false,
            sort_open: false,
        }
    }
}
impl Render for CommandFiltersTabsPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = CommandStyle::current(SurfaceLevel::current(window).elevated(2), cx);
        let mut filter_tokens = ComponentTheme::current(cx);
        filter_tokens.size = ControlSize::Compact;
        let mut filter_style = SelectStyle::new(filter_tokens);
        filter_style.variant = SelectVariant::Borderless;
        let kind = select(
            "command-type",
            Selection::Single(Some(self.kind)),
            self.kind_open,
            filter_style.clone(),
            window,
            cx,
        )
        .trigger_style(StyleRefinement::default().w_auto().min_w(px(0.)))
        .accessibility_label("Type")
        .item(SelectItem::new("all", "all", "All types"))
        .item(SelectItem::new("Actions", "Actions", "Actions"))
        .item(SelectItem::new("Go to", "Go to", "Go to"))
        .item(SelectItem::new("Help", "Help", "Help"))
        .on_open_change({
            let listener = cx.listener(|this, open: &bool, _, cx| {
                this.kind_open = *open;
                cx.notify();
            });
            move |next, _, window, cx| listener(&next, window, cx)
        })
        .on_value_change({
            let listener = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
                let Selection::Single(Some(value)) = value else {
                    panic!("Command kind filter requires one value");
                };
                this.kind = *value;
                cx.notify();
            });
            move |next, _, window, cx| listener(&next, window, cx)
        });
        let sort = select(
            "command-sort",
            Selection::Single(Some(self.sort)),
            self.sort_open,
            filter_style,
            window,
            cx,
        )
        .trigger_style(StyleRefinement::default().w_auto().min_w(px(0.)))
        .accessibility_label("Sort")
        .item(SelectItem::new("default", "default", "Default order"))
        .item(SelectItem::new("az", "az", "A to Z"))
        .on_open_change({
            let listener = cx.listener(|this, open: &bool, _, cx| {
                this.sort_open = *open;
                cx.notify();
            });
            move |next, _, window, cx| listener(&next, window, cx)
        })
        .on_value_change({
            let listener = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
                let Selection::Single(Some(value)) = value else {
                    panic!("Command sort filter requires one value");
                };
                this.sort = *value;
                cx.notify();
            });
            move |next, _, window, cx| listener(&next, window, cx)
        });
        let filters = command_filters(
            [kind.into_any_element(), sort.into_any_element()],
            cx,
        );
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
        .filters(filters)
        .placeholder("Type a command or search…")
        .empty("No results.")
        .on_query_change(cx.listener(|this, query: &SharedString, _, cx| {
            this.query = query.clone();
            cx.notify();
        }));
        let mut rows = vec![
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
        ];
        rows.retain(|(_, _, _, group, _, _)| self.kind == "all" || self.kind == *group);
        if self.sort == "az" {
            rows.sort_by_cached_key(|row| row.1.to_lowercase());
        }
        for (id, label, icon, group, disabled, description) in rows {
            if self.tab != ElementId::from("all") && self.tab != ElementId::from(group) {
                continue;
            }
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
