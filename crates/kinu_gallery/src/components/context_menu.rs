use crate::theme::Theme;
use crate::ui::context_menu::{context_menu, context_submenu};
use crate::ui::utils::presentation::ComponentTheme;
use crate::ui::menu::{MenuItemVariant, MenuKind, item_variant};
use gpui::{Context, ElementId, IntoElement, Render, Window, div, prelude::*, px};
use kinu_ui::{MenuChoice, MenuChoices, MenuGroup, MenuItem, Selection};

pub struct BasicContextMenuExample {
    open: bool,
    path: Vec<ElementId>,
    options: Selection<&'static str>,
    person: Selection<&'static str>,
}
impl BasicContextMenuExample {
    pub fn new() -> Self {
        Self {
            open: false,
            path: Vec::new(),
            options: Selection::Multiple(vec!["bookmarks"]),
            person: Selection::Single(Some("pedro")),
        }
    }
}
impl Render for BasicContextMenuExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let tokens = ComponentTheme::current(cx);
        let metrics = tokens.size.metrics(&tokens);
        let region = div()
            .w_full()
            .aspect_ratio(16. / 9.)
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(tokens.shape.radii(&tokens).container))
            .border_1()
            .border_dashed()
            .border_color(theme.border)
            .font_family(tokens.typography.family.clone())
            .font_variations(tokens.typography.normal.variations())
            .text_color(theme.foreground)
            .text_size(px(metrics.text_size))
            .line_height(px(metrics.line_height))
            .child("Right click here");
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let path = cx.listener(|this, value: &Vec<ElementId>, _, cx| {
            this.path = value.clone();
            cx.notify();
        });
        let options = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.options = value.clone();
            cx.notify();
        });
        let person = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.person = value.clone();
            cx.notify();
        });
        let destructive = item_variant(MenuKind::Context, MenuItemVariant::Destructive, window, cx);
        let menu = context_menu("browser", self.open, region, window, cx)
            .content(div().w(px(288.)))
            .open_path(self.path.clone())
            .item(MenuItem::new("back", "back", "Back").shortcut("⌘["))
            .item(
                MenuItem::new("forward", "forward", "Forward")
                    .shortcut("⌘]")
                    .disabled(true),
            )
            .item(MenuItem::new("reload", "reload", "Reload").shortcut("⌘R"))
            .submenu(
                context_submenu("tools", "More Tools")
                    .item(MenuItem::new("save-page", "save-page", "Save Page..."))
                    .item(MenuItem::new(
                        "create-shortcut",
                        "create-shortcut",
                        "Create Shortcut...",
                    ))
                    .item(MenuItem::new(
                        "name-window",
                        "name-window",
                        "Name Window...",
                    ))
                    .separator(div())
                    .item(MenuItem::new(
                        "developer-tools",
                        "developer-tools",
                        "Developer Tools",
                    ))
                    .separator(div())
                    .item(MenuItem::new("delete", "delete", "Delete").row_appearance(destructive)),
            )
            .separator(div())
            .choices(
                MenuChoices::new("browser-options", self.options.clone())
                    .item(MenuChoice::new("bookmarks", "bookmarks", "Show Bookmarks"))
                    .item(MenuChoice::new("full-urls", "full-urls", "Show Full URLs"))
                    .on_value_change(move |value, window, cx| options(value, window, cx)),
            )
            .separator(div())
            .group(
                MenuGroup::new("people").label("People").choices(
                    MenuChoices::new("person", self.person.clone())
                        .item(MenuChoice::new("pedro", "pedro", "Pedro Duarte"))
                        .item(MenuChoice::new("colm", "colm", "Colm Tuite"))
                        .on_value_change(move |value, window, cx| person(value, window, cx)),
                ),
            )
            .on_open_change(move |open, _, window, cx| change(&open, window, cx))
            .on_open_path_change(move |value, _, window, cx| path(&value.to_vec(), window, cx));
        div()
            .w_full()
            .max_w(px(320.))
            .min_w(px(0.))
            .flex_none()
            .child(menu)
    }
}
