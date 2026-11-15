use crate::ui::button::{Button, ButtonVariant};
use crate::ui::sidebar::{
    SidebarChange, SidebarMenuItem, SidebarState, SidebarStyle, SidebarVariant, sidebar,
    sidebar_menu,
};
use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, Window, div, px};

pub struct SidebarAnatomyPreview {
    state: SidebarState,
    home: bool,
}
impl SidebarAnatomyPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            state: SidebarState {
                open: true,
                mobile_open: false,
                width: px(256.),
            },
            home: true,
        }
    }
}
impl Render for SidebarAnatomyPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = SidebarStyle::current(SidebarVariant::Sidebar, cx);
        let menu = sidebar_menu("navigation", style.clone(), window, cx)
            .item(
                SidebarMenuItem::new("home", "Home")
                    .selected(self.home)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home = true;
                        cx.notify();
                    })),
            )
            .item(
                SidebarMenuItem::new("settings", "Settings")
                    .selected(!self.home)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home = false;
                        cx.notify();
                    })),
            );
        let current = if self.home { "Home" } else { "Settings" };
        div().w_full().h(px(360.)).child(
            sidebar("app-shell", self.state, style, window, cx)
                .on_change(cx.listener(|this, change: &SidebarChange, _, cx| {
                    this.state = change.state;
                    cx.notify();
                }))
                .sidebar(move |_, _, _, _| menu)
                .main(move |_, actions, _, _| {
                    div()
                        .flex()
                        .flex_col()
                        .p(px(16.))
                        .gap(px(16.))
                        .child(
                            Button::new("toggle")
                                .label("Toggle sidebar")
                                .variant(ButtonVariant::Ghost)
                                .on_click(move |_, window, cx| actions.toggle(window, cx)),
                        )
                        .child(current)
                }),
        )
    }
}
