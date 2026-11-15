pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod calendar {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/calendar.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/calendar.rs"
                ));
            }
        }
    }
}
#[path = "../src/components/calendar_anatomy.rs"]
mod anatomy;
#[path = "../src/components/calendar.rs"]
mod basic;

#[test]
fn examples_and_anatomy_are_complete_controlled_render_views() {
    fn view<V: gpui::Render>(_: fn(&mut gpui::Context<V>) -> V) {}
    view(basic::CalendarPreview::new);
    view(anatomy::FlowCalendarAnatomy::new);
}

#[path = "../src/components/calendar_range.rs"]
mod range;

#[path = "../src/components/calendar_booked.rs"]
mod booked;

#[path = "../src/components/calendar_available.rs"]
mod available;

#[path = "../src/components/calendar_detail.rs"]
mod detail;

#[path = "../src/components/calendar_week_numbers.rs"]
mod week_numbers;

#[path = "../src/components/calendar_stacked.rs"]
mod stacked;

#[test]
fn additional_examples_are_independent_controlled_render_views() {
    fn view<V: gpui::Render>(_: fn(&mut gpui::Context<V>) -> V) {}
    view(range::CalendarRangePreview::new);
    view(booked::CalendarBookedPreview::new);
    view(available::CalendarAvailablePreview::new);
    view(detail::CalendarDetailPreview::new);
    view(week_numbers::CalendarWeekNumbersPreview::new);
    view(stacked::CalendarStackedPreview::new);
}

#[gpui::test]
fn standalone_stacked_weekday_background_matches_the_gallery_page(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext;
    use kinu_gallery_components::ui::utils::presentation::{ThemeScheme, ComponentTheme};
    for (scheme, flow_scheme) in [
        (kinu_ui::ColorScheme::Light, ThemeScheme::Light),
        (kinu_ui::ColorScheme::Dark, ThemeScheme::Dark),
    ] {
        let expected = cx.update(|cx| {
            kinu_gallery_theme::install(cx).unwrap();
            kinu_ui::ColorScheme::set_override(Some(scheme), cx);
            gpui::Hsla::from((ComponentTheme::current(cx).extras(flow_scheme)).background)
        });
        let (_, window) = cx.add_window_view(|_, cx| ScopedCalendar {
            child: cx.new(kinu_gallery_components::calendar_stacked::CalendarStackedPreview::new),
            surface: None,
        });
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.update(|window, _| check_weekday_background(window, expected));
    }
}

fn check_weekday_background(window: &mut gpui::Window, expected: gpui::Hsla) {
    let scale = window.scale_factor();
    let rows: Vec<_> = window
        .painted_quads()
        .into_iter()
        .filter(|quad| {
            (quad.bounds.size.width.0 / scale - 252.).abs() < 0.01
                && (quad.bounds.size.height.0 / scale - 28.).abs() < 0.01
        })
        .collect();
    assert_eq!(
        rows.len(),
        1,
        "The actual stacked preview paints one sticky weekday row"
    );
    assert_eq!(
        rows[0].background.as_solid(),
        Some(expected),
        "Weekday backgrounds must follow the explicit surrounding surface, or the shared page background when unscoped"
    );
}

struct ScopedCalendar {
    child: gpui::Entity<kinu_gallery_components::calendar_stacked::CalendarStackedPreview>,
    surface: Option<kinu_gallery_components::ui::utils::presentation::SurfaceLevel>,
}
impl gpui::Render for ScopedCalendar {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{IntoElement, ParentElement, Styled};
        let frame = gpui::div().flex().items_start().child(self.child.clone());
        match self.surface {
            Some(surface) => surface.scope(frame).into_any_element(),
            None => frame.into_any_element(),
        }
    }
}

#[gpui::test]
fn stacked_weekday_background_preserves_explicit_surface_one_and_elevated_surfaces(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::AppContext;
    use kinu_gallery_components::ui::utils::presentation::{ThemeScheme, SurfaceLevel, ComponentTheme};
    for (scheme, flow_scheme) in [
        (kinu_ui::ColorScheme::Light, ThemeScheme::Light),
        (kinu_ui::ColorScheme::Dark, ThemeScheme::Dark),
    ] {
        for surface in [SurfaceLevel::One, SurfaceLevel::Three] {
            let expected = cx.update(|cx| {
                kinu_gallery_theme::install(cx).unwrap();
                kinu_ui::ColorScheme::set_override(Some(scheme), cx);
                surface.color(flow_scheme, &ComponentTheme::current(cx))
            });
            let (_, window) = cx.add_window_view(|_, cx| ScopedCalendar {
                child: cx.new(kinu_gallery_components::calendar_stacked::CalendarStackedPreview::new),
                surface: Some(surface),
            });
            window.update(|window, cx| window.draw(cx).clear(cx));
            window.update(|window, _| check_weekday_background(window, expected));
        }
    }
}
