use crate::ui::icon::IconName;
use crate::ui::select::{SelectStyle, select, select_icon};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{SelectGroup, SelectGroupLabel, SelectItem, SelectSeparator, Selection};

pub struct SelectGroupsPreview {
    value: Selection<&'static str>,
    open: bool,
}
impl SelectGroupsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: Selection::Single(None),
            open: false,
        }
    }
}
impl Render for SelectGroupsPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        select(
            "settings",
            self.value.clone(),
            self.open,
            SelectStyle::current(cx),
            window,
            cx,
        )
        .placeholder("Settings…")
        .accessibility_label("Settings")
        .group(
            SelectGroup::new("account")
                .label(SelectGroupLabel::new("Account"))
                .item(
                    SelectItem::new("profile", "profile", "Profile")
                        .icon(select_icon(IconName::User, cx)),
                )
                .item(
                    SelectItem::new("email", "email", "Email")
                        .icon(select_icon(IconName::Mail, cx)),
                ),
        )
        .separator(SelectSeparator::new("settings-divider"))
        .group(
            SelectGroup::new("preferences")
                .label(SelectGroupLabel::new("Preferences"))
                .item(
                    SelectItem::new("notifications", "notifications", "Notifications")
                        .icon(select_icon(IconName::Bell, cx)),
                )
                .item(
                    SelectItem::new("privacy", "privacy", "Privacy")
                        .icon(select_icon(IconName::Shield, cx)),
                ),
        )
        .on_open_change(move |next, _, window, cx| open(&next, window, cx))
        .on_value_change(move |next, _, window, cx| change(next, window, cx))
    }
}
