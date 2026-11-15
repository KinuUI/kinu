use crate::ui::button::{Button, ButtonVariant};
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_icon, dropdown_menu};
use crate::ui::icon::IconName;
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{MenuChoice, MenuChoices, Selection};

pub struct DropdownPreview {
    open: bool,
    selected: Selection<u8>,
}
impl DropdownPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            selected: Selection::Single(Some(0)),
        }
    }
}
impl Render for DropdownPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let change = cx.listener(|this, value: &Selection<u8>, _, cx| {
            this.selected = value.clone();
            cx.notify();
        });
        let choices = MenuChoices::new("views", self.selected.clone())
            .item(
                MenuChoice::new("teamspaces", 0, "Teamspaces")
                    .icon_with_state(dropdown_icon(IconName::SquareLibrary, cx)),
            )
            .item(
                MenuChoice::new("recents", 1, "Recents")
                    .icon_with_state(dropdown_icon(IconName::Clock, cx)),
            )
            .item(
                MenuChoice::new("favorites", 2, "Favorites")
                    .icon_with_state(dropdown_icon(IconName::Star, cx)),
            )
            .item(
                MenuChoice::new("shared", 3, "Shared")
                    .icon_with_state(dropdown_icon(IconName::Users, cx)),
            )
            .item(
                MenuChoice::new("private", 4, "Private")
                    .icon_with_state(dropdown_icon(IconName::Lock, cx)),
            )
            .on_value_change(move |value, window, cx| change(value, window, cx));
        dropdown_menu::<()>(
            "dropdown",
            self.open,
            Button::new("open-menu")
                .label("Open menu")
                .variant(ButtonVariant::Ghost),
            DropdownStyle::current(cx),
            window,
            cx,
        )
        .choices(choices)
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
