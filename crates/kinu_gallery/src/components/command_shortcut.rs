use crate::ui::button::{Button, ButtonVariant};
use crate::ui::command::{CommandStyle, command, command_dialog, command_item, command_shortcut};
use crate::ui::utils::presentation::SurfaceLevel;
use crate::ui::icon::IconName;
use gpui::{
    Context, ElementId, FocusHandle, InteractiveElement, IntoElement, Keystroke, ParentElement,
    Render, SharedString, Styled, Window, div,
};

pub struct CommandShortcutPreview {
    query: SharedString,
    open: bool,
    scope: FocusHandle,
}
impl CommandShortcutPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            query: "".into(),
            open: false,
            scope: cx.focus_handle(),
        }
    }
}
impl Render for CommandShortcutPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = CommandStyle::current(SurfaceLevel::current(window).elevated(4), cx);
        let caps = command_shortcut(&["mod+p".into()], window, cx);
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let shortcut = kinu_ui::CommandDialogShortcut::new(
            "command-dialog-shortcut",
            Keystroke::parse("secondary-p").expect("Valid command shortcut"),
            self.open,
            Some(self.scope.clone()),
            move |open, window, cx| change(&open, window, cx),
        )
        .expect("A command shortcut includes the platform modifier");
        let query = self.query.clone();
        let query_change = cx.listener(|this, query: &SharedString, _, cx| {
            this.query = query.clone();
            cx.notify();
        });
        let activate = cx.listener(|this, _: &SharedString, _, cx| {
            this.open = false;
            cx.notify();
        });
        let open_change = cx.listener(|this, &open, _, cx| {
            this.open = open;
            cx.notify();
        });
        let dialog = command_dialog(
            "command-menu-dialog",
            self.open,
            style,
            move |style, window, cx| {
                let mut menu = command("dialog-commands", query, style.clone(), window, cx)
                    .placeholder("Type a command or search…")
                    .empty("No results.")
                    .on_query_change(query_change)
                    .on_activate(activate);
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
            },
            window,
            cx,
        )
        .on_open_change(move |open, _, window, cx| open_change(&open, window, cx));
        div()
            .track_focus(&self.scope)
            .child(shortcut)
            .flex()
            .items_center()
            .justify_center()
            .child(
                Button::new("open-command-menu")
                    .variant(ButtonVariant::Secondary)
                    .label("Open")
                    .child(caps)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open = true;
                        cx.notify();
                    })),
            )
            .child(dialog)
    }
}
