use crate::ui::date_picker::{DatePickerStyle, DatePickerTimeStyle, DatePickerVariant, date_picker};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{
    CalendarDate,
    DatePickerLayout,
    DatePickerTimeValue,
    HourCycle,
    TimeFieldOptions,
    TimeOfDay,
    TimeRange,
};

pub struct DatePickerAutoPreview {
    selected: Option<CalendarDate>,
    month: CalendarDate,
    today: CalendarDate,
    open: bool,
    time: DatePickerTimeValue,
}

impl DatePickerAutoPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let today = CalendarDate::from_ymd_opt(2026, 11, 10).expect("Valid example date");
        Self {
            selected: Some(today),
            month: today,
            today,
            open: false,
            time: DatePickerTimeValue::Range(Some(
                TimeRange::new(
                    TimeOfDay::new(11, 0).expect("Valid start"),
                    TimeOfDay::new(12, 45).expect("Valid end"),
                )
                .expect("End follows start"),
            )),
        }
    }
}

impl Render for DatePickerAutoPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        let time = cx.listener(|this, value: &DatePickerTimeValue, _, cx| {
            this.time = *value;
            cx.notify();
        });
        let mut style = DatePickerStyle::current(cx);
        style.variant = DatePickerVariant::Outline;
        style.time = Some(DatePickerTimeStyle {
            value: self.time,
            options: TimeFieldOptions {
                hour_cycle: HourCycle::H24,
                step_minutes: 15,
                after: None,
                initial_reference: TimeOfDay::new(11, 0).expect("Valid reference time"),
            },
            layout: DatePickerLayout::Auto,
        });
        let picker = date_picker(
            "date-picker",
            self.selected,
            self.month,
            self.today,
            self.open,
            style,
            window,
            cx,
        )
        .on_time_change(move |value, window, cx| time(&value, window, cx))
        .on_change(move |selected, _, window, cx| value(&selected, window, cx))
        .on_month_change(move |date, window, cx| month(&date, window, cx))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx));
        div().w(px(280.)).child(picker)
    }
}
