use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder,
};

/// Completion status independent of the application's progress presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressStatus {
    Indeterminate,
    Progressing,
    Complete,
}

/// A finite progress range and its optional current value.
/// Values outside the range are clamped. None means the amount is unknown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressState {
    value: Option<f64>,
    min: f64,
    max: f64,
}
impl ProgressState {
    pub fn new(value: Option<f64>, min: f64, max: f64) -> Self {
        assert!(
            min.is_finite() && max.is_finite() && max > min && (max - min).is_finite(),
            "Numeric range must be finite with max > min: min={min}, max={max}"
        );
        assert!(
            value.is_none_or(f64::is_finite),
            "Numeric value must be finite: value={value:?}"
        );
        Self {
            value: value.map(|value| value.clamp(min, max)),
            min,
            max,
        }
    }
    pub fn value(self) -> Option<f64> {
        self.value
    }
    pub fn min(self) -> f64 {
        self.min
    }
    pub fn max(self) -> f64 {
        self.max
    }
    pub fn fraction(self) -> Option<f64> {
        self.value
            .map(|value| (value - self.min) / (self.max - self.min))
    }
    pub fn status(self) -> ProgressStatus {
        match self.value {
            None => ProgressStatus::Indeterminate,
            Some(value) if value == self.max => ProgressStatus::Complete,
            Some(_) => ProgressStatus::Progressing,
        }
    }
}

/// A presentation-independent progress root with numeric accessibility semantics.
///
/// The application supplies the same ProgressState to its track, indicator and
/// value label. Indeterminate progress omits the current numeric value. Progress
/// is informational and does not enter Tab traversal or expose activation actions.
#[derive(IntoElement)]
pub struct Progress {
    element: Stateful<Div>,
    state: ProgressState,
    value_text: Option<SharedString>,
}
impl Progress {
    pub fn new(id: impl Into<ElementId>, state: ProgressState) -> Self {
        Self {
            element: div().id(id),
            state,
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
impl Styled for Progress {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for Progress {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements);
    }
}
impl RenderOnce for Progress {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        range_semantics(
            self.element.role(Role::ProgressIndicator),
            self.state,
            self.value_text,
        )
    }
}

/// Projects shared range semantics without choosing a role or presentation.
pub(super) fn range_semantics(
    element: Stateful<Div>,
    state: ProgressState,
    value_text: Option<SharedString>,
) -> Stateful<Div> {
    element
        .aria_min_numeric_value(state.min)
        .aria_max_numeric_value(state.max)
        .when_some(state.value, |element, value| {
            element.aria_numeric_value(value)
        })
        .when_some(value_text, |element, text| element.aria_value(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Element as _, Render, TestAppContext};
    #[test]
    fn ranges_clamping_and_status_are_consistent() {
        let state = ProgressState::new(Some(60.), 20., 100.);
        assert_eq!(state.fraction(), Some(0.5));
        assert_eq!(state.status(), ProgressStatus::Progressing);
        assert_eq!(ProgressState::new(Some(-10.), 20., 100.).value(), Some(20.));
        let complete = ProgressState::new(Some(120.), 20., 100.);
        assert_eq!(complete.status(), ProgressStatus::Complete);
        assert_eq!(complete.fraction(), Some(1.));
        let unknown = ProgressState::new(None, 20., 100.);
        assert_eq!(unknown.status(), ProgressStatus::Indeterminate);
        assert_eq!(unknown.fraction(), None);
    }
    #[test]
    fn invalid_ranges_and_nonfinite_values_are_rejected() {
        for (value, min, max) in [
            (Some(0.), 1., 1.),
            (Some(0.), 10., 0.),
            (Some(f64::NAN), 0., 100.),
            (Some(f64::INFINITY), 0., 100.),
            (None, 0., f64::INFINITY),
            (None, -f64::MAX, f64::MAX),
        ] {
            assert!(std::panic::catch_unwind(|| ProgressState::new(value, min, max)).is_err());
        }
    }
    struct Harness;
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    #[gpui::test]
    fn accessible_range_value_text_and_indeterminate_state(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Harness);
        cx.update(|window, cx| {
            for value in [Some(60.), None, Some(100.)] {
                let element = Progress::new("export", ProgressState::new(value, 20., 100.))
                    .accessibility_label("Export data")
                    .value_text("Exporting records")
                    .render(window, cx)
                    .into_element();
                assert_eq!(element.a11y_role(), Some(Role::ProgressIndicator));
                let mut node = gpui::accesskit::Node::new(Role::ProgressIndicator);
                element.write_a11y_info(&mut node);
                assert_eq!(node.label(), Some("Export data"));
                assert_eq!(node.numeric_value(), value);
                assert_eq!(node.min_numeric_value(), Some(20.));
                assert_eq!(node.max_numeric_value(), Some(100.));
                assert_eq!(node.value(), Some("Exporting records"));
                assert!(!node.supports_action(gpui::accesskit::Action::Click));
                assert!(!node.supports_action(gpui::accesskit::Action::Focus));
            }
        });
    }
}
