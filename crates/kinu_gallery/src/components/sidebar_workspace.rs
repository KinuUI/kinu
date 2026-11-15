use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_menu};
use crate::ui::utils::presentation::ComponentTheme;
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::sidebar::{
    SidebarChange, SidebarMenuItem, SidebarState, SidebarStyle, SidebarVariant, sidebar,
    sidebar_input, sidebar_menu,
};
use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, SharedString, Window, div, px};
use kinu_ui::MenuItem;
use kinu_ui::{ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};

pub struct SidebarWorkspacePreview {
    sidebar: SidebarState,
    current: SharedString,
    query: SharedString,
    workspace: SharedString,
    workspace_open: bool,
}
impl SidebarWorkspacePreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            sidebar: SidebarState {
                open: true,
                mobile_open: false,
                width: px(256.),
            },
            current: "Chat".into(),
            query: "".into(),
            workspace: "Acme".into(),
            workspace_open: false,
        }
    }
}
impl Render for SidebarWorkspacePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);

        let style = SidebarStyle::new(tokens.clone(), SidebarVariant::Sidebar);
        let mut menu = sidebar_menu("workspace-menu", style.clone(), window, cx)
            .accessibility_label("Workspace")
            .hover_enabled(!self.workspace_open);
        let query = self.query.to_lowercase();
        for (label, icon) in [
            ("Chat", IconName::MessageCircle),
            ("Agents", IconName::Brain),
            ("Knowledge", IconName::SquareLibrary),
            ("Runs", IconName::Play),
            ("Evals", IconName::Check),
        ]
        .into_iter()
        .map(|(label, icon)| (label.to_owned(), icon))
        .collect::<Vec<_>>()
        {
            if !label.to_lowercase().contains(&query) {
                continue;
            }
            let selected = self.current.as_ref() == label.as_str();
            let next = SharedString::from(label.clone());
            menu = menu.item(
                SidebarMenuItem::new(label.clone(), label)
                    .selected(selected)
                    .icon(Icon::new(icon).size(16.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.current = next.clone();
                        cx.notify();
                    })),
            );
        }
        let viewport = scroll_fade(
            ScrollAreaViewport::new()
                .accessibility_label("Workspace navigation")
                .child(ScrollAreaContent::new().min_w_0().w_full().child(menu)),
            gpui::Axis::Vertical,
        );
        let content = scroll_area(
            "navigation-scroll",
            viewport,
            ScrollAreaAxes::Vertical,
            tokens.clone(),
            window,
            cx,
        )
        .min_h_0()
        .flex_1()
        .w_full();
        let search = sidebar_input("navigation-search", self.query.clone(), window, cx)
            .placeholder("Search")
            .accessibility_label("Search navigation")
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.query = value.clone();
                cx.notify();
            }));
        let settings = Button::new("settings")
            .label("Settings")
            .variant(ButtonVariant::Ghost)
            .tokens(tokens.clone())
            .icon_start(Icon::new(IconName::Settings).size(16.))
            .on_click(cx.listener(|this, _, _, cx| {
                this.current = "Settings".into();
                cx.notify();
            }));
        let change_workspace = cx.listener(|this, value: &SharedString, _, cx| {
            this.workspace = value.clone();
            cx.notify();
        });
        let workspace_open = cx.listener(|this, open: &bool, _, cx| {
            this.workspace_open = *open;
            cx.notify();
        });
        let workspace = dropdown_menu(
            "workspace-switcher",
            self.workspace_open,
            Button::new("workspace-trigger")
                .label(self.workspace.clone())
                .accessibility_label("Switch workspace")
                .variant(ButtonVariant::Ghost)
                .tokens(tokens.clone())
                .icon_start(Icon::new(IconName::SquareLibrary).size(16.)),
            DropdownStyle::new(tokens.clone()),
            window,
            cx,
        )
        .item(MenuItem::new("acme", SharedString::from("Acme"), "Acme"))
        .item(MenuItem::new(
            "personal",
            SharedString::from("Personal"),
            "Personal",
        ))
        .on_invoke(move |value, window, cx| change_workspace(value, window, cx))
        .on_open_change(move |open, _, window, cx| workspace_open(&open, window, cx));
        let current = self.current.clone();
        let panel_tokens = tokens.clone();
        let main_tokens = tokens.clone();
        let shell =
            sidebar("workspace-sidebar", self.sidebar, style, window, cx)
                .on_change(cx.listener(|this, change: &SidebarChange, _, cx| {
                    this.sidebar = change.state;
                    cx.notify();
                }))
                .sidebar(move |_, actions, _, _| {
                    div()
                        .flex()
                        .flex_col()
                        .size_full()
                        .min_h_0()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(workspace)
                                .child(
                                    Button::new("close-sidebar")
                                        .size(ButtonSize::IconCompact)
                                        .w(px(24.))
                                        .h(px(24.))
                                        .accessibility_label("Close sidebar")
                                        .variant(ButtonVariant::Ghost)
                                        .tokens(panel_tokens.clone())
                                        .icon_start(Icon::new(IconName::Panel).size(16.))
                                        .on_click(move |_, window, cx| actions.close(window, cx)),
                                ),
                        )
                        .child(search)
                        .child(content)
                        .child(settings)
                })
                .main(move |_, actions, _, _| {
                    div()
                        .flex()
                        .flex_col()
                        .size_full()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .p(px(12.))
                                .child(
                                    Button::new("toggle-sidebar")
                                        .size(ButtonSize::IconCompact)
                                        .w(px(24.))
                                        .h(px(24.))
                                        .accessibility_label("Toggle sidebar")
                                        .variant(ButtonVariant::Ghost)
                                        .tokens(main_tokens.clone())
                                        .icon_start(Icon::new(IconName::Panel).size(16.))
                                        .on_click(move |_, window, cx| actions.toggle(window, cx)),
                                )
                                .child("Workspace"),
                        )
                        .child(
                            div().flex_1().min_w_0().p(px(24.)).child(
                                div().text_size(px(22.)).line_height(px(28.)).child(current),
                            ),
                        )
                });
        div().w_full().h(px(480.)).child(shell)
    }
}
