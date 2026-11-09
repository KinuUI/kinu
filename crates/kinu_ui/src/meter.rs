use crate::{ProgressState, progress::range_semantics};
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
};

/// A finite measurement with a known value, clamped to its range.
/// Unlike progress, a meter cannot represent an indeterminate amount.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterValue {
    state: ProgressState,
}
impl MeterValue {
    pub fn new(value: f64, min: f64, max: f64) -> Self {
        Self {
            state: ProgressState::new(Some(value), min, max),
        }
    }
    pub fn value(self) -> f64 {
        self.state
            .value()
            .expect("MeterValue always has a known value")
    }
    pub fn min(self) -> f64 {
        self.state.min()
    }
    pub fn max(self) -> f64 {
        self.state.max()
    }
    pub fn fraction(self) -> f64 {
        self.state
            .fraction()
            .expect("MeterValue always has a known fraction")
    }
}

/// A presentation-independent measurement with meter accessibility semantics.
///
/// The caller supplies labels, track, indicator, units and formatting. The root
/// reports a known value within its range and does not register focus or actions.
#[derive(IntoElement)]
pub struct Meter {
    element: Stateful<Div>,
    value: MeterValue,
    value_text: Option<SharedString>,
}
impl Meter {
    pub fn new(id: impl Into<ElementId>, value: MeterValue) -> Self {
        Self {
            element: div().id(id),
            value,
            value_text: None,
        }
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    pub fn value_text(mut self, text: impl Into<SharedString>) -> Self {
        self.value_text = Some(text.into());
        self
    }
}
impl Styled for Meter {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for Meter {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements);
    }
}
impl RenderOnce for Meter {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        range_semantics(
            self.element.role(Role::Meter),
            self.value.state,
            self.value_text,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Element as _, Render, TestAppContext};
    #[test]
    fn custom_range_clamping_and_fraction() {
        let value = MeterValue::new(60., 20., 100.);
        assert_eq!(
            (value.value(), value.min(), value.max(), value.fraction()),
            (60., 20., 100., 0.5)
        );
        assert_eq!(MeterValue::new(-1., 20., 100.).fraction(), 0.);
        assert_eq!(MeterValue::new(120., 20., 100.).fraction(), 1.);
    }
    #[test]
    fn invalid_measurements_are_rejected() {
        for (value, min, max) in [
            (f64::NAN, 0., 100.),
            (f64::INFINITY, 0., 100.),
            (50., 100., 0.),
        ] {
            assert!(std::panic::catch_unwind(|| MeterValue::new(value, min, max)).is_err());
        }
    }
    struct Harness;
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    #[gpui::test]
    fn accessibility_reports_measurement_units_and_no_actions(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Harness);
        cx.update(|window, cx| {
            for value in [0., 60., 200.] {
                let element = Meter::new("storage", MeterValue::new(value, 0., 200.))
                    .accessibility_label("Storage used")
                    .value_text(format!("{value} GB of 200 GB"))
                    .render(window, cx)
                    .into_element();
                assert_eq!(element.a11y_role(), Some(Role::Meter));
                let mut node = gpui::accesskit::Node::new(Role::Meter);
                element.write_a11y_info(&mut node);
                assert_eq!(node.label(), Some("Storage used"));
                assert_eq!(node.numeric_value(), Some(value));
                assert_eq!(node.min_numeric_value(), Some(0.));
                assert_eq!(node.max_numeric_value(), Some(200.));
                assert_eq!(node.value(), Some(format!("{value} GB of 200 GB").as_str()));
                assert!(!node.supports_action(gpui::accesskit::Action::Click));
                assert!(!node.supports_action(gpui::accesskit::Action::Focus));
            }
        });
    }
}
