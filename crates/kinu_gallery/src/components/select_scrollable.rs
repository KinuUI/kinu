use crate::ui::icon::IconName;
use crate::ui::select::{SelectStyle, select, trigger_icon};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{SelectItem, Selection};

pub struct SelectScrollablePreview {
    value: Selection<&'static str>,
    open: bool,
}
impl SelectScrollablePreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: Selection::Single(None),
            open: false,
        }
    }
}
impl Render for SelectScrollablePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        let options = [
            ("utc-8", "(UTC-8) Pacific Time"),
            ("utc-7", "(UTC-7) Mountain Time"),
            ("utc-6", "(UTC-6) Central Time"),
            ("utc-5", "(UTC-5) Eastern Time"),
            ("utc-4", "(UTC-4) Atlantic Time"),
            ("utc-3", "(UTC-3) Buenos Aires"),
            ("utc-1", "(UTC-1) Azores"),
            ("utc+0", "(UTC+0) London"),
            ("utc+1", "(UTC+1) Paris"),
            ("utc+2", "(UTC+2) Helsinki"),
            ("utc+3", "(UTC+3) Moscow"),
            ("utc+5:30", "(UTC+5:30) Mumbai"),
            ("utc+8", "(UTC+8) Singapore"),
            ("utc+9", "(UTC+9) Tokyo"),
            ("utc+10", "(UTC+10) Sydney"),
            ("utc+12", "(UTC+12) Auckland"),
        ];
        let mut control = select(
            "timezone",
            self.value.clone(),
            self.open,
            SelectStyle::current(cx),
            window,
            cx,
        )
        .placeholder("Select timezone…")
        .accessibility_label("Timezone")
        .leading_icon(trigger_icon(IconName::Globe, cx));
        for (value, label) in options {
            control = control.item(SelectItem::new(value, value, label));
        }
        control
            .on_open_change(move |next, _, window, cx| open(&next, window, cx))
            .on_value_change(move |next, _, window, cx| change(next, window, cx))
    }
}
