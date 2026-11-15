use crate::ui::icon::IconName;
use crate::ui::select::{SelectStyle, select, select_icon, trigger_icon};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{SelectItem, Selection};

pub struct SelectIconsPreview {
    value: Selection<&'static str>,
    open: bool,
}
impl SelectIconsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: Selection::Single(Some("system")),
            open: false,
        }
    }
}
impl Render for SelectIconsPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        let icon = match self.value {
            Selection::Single(Some("light")) => IconName::Sun,
            Selection::Single(Some("dark")) => IconName::Moon,
            _ => IconName::Monitor,
        };
        select(
            "theme",
            self.value.clone(),
            self.open,
            SelectStyle::current(cx),
            window,
            cx,
        )
        .placeholder("Theme")
        .accessibility_label("Theme")
        .leading_icon(trigger_icon(icon, cx))
        .item(
            SelectItem::new("system", "system", "System")
                .icon(select_icon(IconName::Monitor, cx)),
        )
        .item(
            SelectItem::new("light", "light", "Light")
                .icon(select_icon(IconName::Sun, cx)),
        )
        .item(
            SelectItem::new("dark", "dark", "Dark")
                .icon(select_icon(IconName::Moon, cx)),
        )
        .on_open_change(move |next, _, window, cx| open(&next, window, cx))
        .on_value_change(move |next, _, window, cx| change(next, window, cx))
    }
}
