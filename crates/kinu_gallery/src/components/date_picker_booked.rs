use crate::ui::date_picker::{DatePickerStyle, DatePickerVariant, date_picker_value};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{CalendarDate, CalendarValue};

pub struct DatePickerBookedPreview {
    selected: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
    open: bool,
}

impl DatePickerBookedPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let today = CalendarDate::from_ymd_opt(2026, 11, 10).expect("Valid example date");
        Self {
            selected: CalendarValue::Range(None),
            month: today,
            today,
            open: false,
        }
    }
}

impl Render for DatePickerBookedPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = cx.listener(|this, value: &CalendarValue, _, cx| {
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
        let mut style = DatePickerStyle::current(cx);
        style.variant = DatePickerVariant::Outline;
        let today = self.today;
        date_picker_value(
            "date-picker",
            self.selected,
            self.month,
            self.today,
            self.open,
            style,
            window,
            cx,
        )
        .calendar_configuration(move |calendar, _, _| {
            calendar
                .booked_dates(move |date| [3, 4, 5, 11, 12].contains(&(date - today).num_days()))
                .disabled_dates(move |date| date < today)
        })
        .on_value_change(move |selected, _, window, cx| value(&selected, window, cx))
        .on_month_change(move |date, window, cx| month(&date, window, cx))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
