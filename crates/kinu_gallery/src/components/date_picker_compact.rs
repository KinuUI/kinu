use crate::ui::date_picker::{DatePickerStyle, DatePickerVariant, date_picker};
use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::CalendarDate;

pub struct DatePickerCompactPreview {
    selected: Option<CalendarDate>,
    month: CalendarDate,
    today: CalendarDate,
    open: bool,
}

impl DatePickerCompactPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let today = CalendarDate::from_ymd_opt(2026, 11, 10).expect("Valid example date");
        Self {
            selected: None,
            month: today,
            today,
            open: false,
        }
    }
}

impl Render for DatePickerCompactPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        let value = cx.listener(|this, value: &Option<CalendarDate>, _, cx| {
            this.selected = *value;
            cx.notify();
        });
        let month = cx.listener(|this, month: &CalendarDate, _, cx| {
            this.month = *month;
            cx.notify();
        });
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let mut style = DatePickerStyle::new(tokens);
        style.variant = DatePickerVariant::Outline;
        date_picker(
            "date-picker",
            self.selected,
            self.month,
            self.today,
            self.open,
            style,
            window,
            cx,
        )
        .on_change(move |selected, _, window, cx| value(&selected, window, cx))
        .on_month_change(move |date, window, cx| month(&date, window, cx))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
