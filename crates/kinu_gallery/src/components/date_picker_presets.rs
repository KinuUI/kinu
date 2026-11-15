use crate::ui::date_picker::{DatePickerStyle, DatePickerVariant, date_picker_value};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{CalendarDate, CalendarRange, CalendarValue, DatePickerPreset};

pub struct DatePickerPresetsPreview {
    selected: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
    open: bool,
}

impl DatePickerPresetsPreview {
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

impl Render for DatePickerPresetsPreview {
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
        let weekday = today
            .format("%w")
            .to_string()
            .parse::<usize>()
            .expect("Numeric weekday");
        let saturday = (6 + 7 - weekday) % 7;
        style.presets = [
            ("Next 7 days", 0, 6),
            ("Next 14 days", 0, 13),
            ("Next 30 days", 0, 29),
            ("This weekend", saturday, saturday + 1),
        ]
        .into_iter()
        .map(|(label, start, end)| {
            DatePickerPreset::new(
                label,
                CalendarRange::new(
                    today.iter_days().nth(start).expect("Valid preset start"),
                    Some(today.iter_days().nth(end).expect("Valid preset end")),
                ),
            )
        })
        .collect();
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
        .on_value_change(move |selected, _, window, cx| value(&selected, window, cx))
        .on_month_change(move |date, window, cx| month(&date, window, cx))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
