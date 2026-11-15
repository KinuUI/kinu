use crate::ui::calendar::calendar;
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::{CalendarDate, CalendarValue};

pub struct CalendarStackedPreview {
    value: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
}
impl CalendarStackedPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let today = CalendarDate::from_ymd_opt(2026, 11, 10).expect("Valid example date");
        Self {
            value: CalendarValue::Range(None),
            month: today,
            today,
        }
    }
}
impl Render for CalendarStackedPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            cx.notify();
        });
        let month = cx.listener(|this, month: &CalendarDate, _, cx| {
            this.month = *month;
            cx.notify();
        });
        calendar(
            "calendar",
            self.value,
            self.month,
            self.today,
            window,
            cx,
        )
        .number_of_months(std::num::NonZeroUsize::new(2).expect("Two visible months"))
        .orientation(kinu_ui::CalendarOrientation::Vertical)
        .on_change(move |value, _, window, cx| change(&value, window, cx))
        .on_month_change(move |value, window, cx| month(&value, window, cx))
    }
}
