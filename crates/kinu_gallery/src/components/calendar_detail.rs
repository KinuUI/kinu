use crate::ui::calendar::calendar_with_cell_size;
use crate::ui::utils::presentation::ComponentTheme;
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window};
use kinu_ui::{CalendarDate, CalendarValue, Datelike};

pub struct CalendarDetailPreview {
    value: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
}
impl CalendarDetailPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let today = CalendarDate::from_ymd_opt(2026, 11, 10).expect("Valid example date");
        Self {
            value: CalendarValue::Single(Some(today)),
            month: today,
            today,
        }
    }
}
impl Render for CalendarDetailPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            cx.notify();
        });
        let month = cx.listener(|this, month: &CalendarDate, _, cx| {
            this.month = *month;
            cx.notify();
        });
        let tokens = ComponentTheme::current(cx);
        calendar_with_cell_size(
            "calendar",
            self.value,
            self.month,
            self.today,
            gpui::px(56.),
            window,
            cx,
        )
        .day_detail({
            let tokens = tokens.clone();
            move |day, state, window, cx| {
                if state.outside {
                    return None;
                }
                let seed = (day.year() as u32)
                    .wrapping_mul(400)
                    .wrapping_add(day.month0() * 32)
                    .wrapping_add(day.day());
                let rate = 99 + ((seed.wrapping_mul(2_654_435_761) >> 8) % 10) * 10;
                let dark = kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark;
                let colors = tokens.extras(if dark {
                    crate::ui::utils::presentation::ThemeScheme::Dark
                } else {
                    crate::ui::utils::presentation::ThemeScheme::Light
                });
                let color = if state.selected && !state.range_middle {
                    gpui::Hsla::from(colors.background)
                } else if rate <= 119 {
                    gpui::Hsla::from(gpui::rgb(if dark { 0x86efac } else { 0x22c55e }))
                } else {
                    gpui::Hsla::from(colors.muted_foreground)
                };
                Some(crate::ui::calendar::day_detail(
                    format!("${rate}"),
                    gpui::div().text_color(color).child(format!("${rate}")),
                    cx,
                ))
            }
        })
        .on_change(move |value, _, window, cx| change(&value, window, cx))
        .on_month_change(move |value, window, cx| month(&value, window, cx))
    }
}
