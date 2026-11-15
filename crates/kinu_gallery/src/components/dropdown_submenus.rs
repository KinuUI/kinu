use crate::ui::button::{Button, ButtonVariant};
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_icon, dropdown_menu, dropdown_submenu};
use crate::ui::icon::IconName;
use gpui::{Context, ElementId, IntoElement, Render, Window};
use kinu_ui::MenuItem;

pub struct DropdownSubmenusPreview {
    open: bool,
    path: Vec<ElementId>,
}
impl DropdownSubmenusPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            path: Vec::new(),
        }
    }
}
impl Render for DropdownSubmenusPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            if !open {
                this.path.clear();
            }
            cx.notify();
        });
        let path = cx.listener(|this, path: &Vec<ElementId>, _, cx| {
            this.path = path.clone();
            cx.notify();
        });
        let mut folders = dropdown_submenu("move-to", "Move to")
            .icon_with_state(dropdown_icon(IconName::Folder, cx));
        for (index, label) in ["Inbox", "Design", "Engineering", "Marketing", "Archive"]
            .into_iter()
            .enumerate()
        {
            folders = folders.item(MenuItem::new(("folder", index), label, label));
        }
        let share = dropdown_submenu("share", "Share")
            .icon_with_state(dropdown_icon(IconName::Link, cx))
            .item(
                MenuItem::new("copy-link", "copy-link", "Copy link")
                    .icon_with_state(dropdown_icon(IconName::Link, cx)),
            )
            .item(
                MenuItem::new("email", "email", "Email")
                    .icon_with_state(dropdown_icon(IconName::Mail, cx)),
            );
        dropdown_menu(
            "report",
            self.open,
            Button::new("report-trigger")
                .label("Q3 report.pdf")
                .variant(ButtonVariant::Ghost),
            DropdownStyle::current(cx),
            window,
            cx,
        )
        .open_path(self.path.clone())
        .submenu(folders)
        .submenu(share)
        .item(
            MenuItem::new("rename", "rename", "Rename")
                .icon_with_state(dropdown_icon(IconName::Pencil, cx)),
        )
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
        .on_open_path_change(move |value, _, window, cx| path(&value.to_vec(), window, cx))
    }
}
