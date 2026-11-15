use super::{DatePicker, DatePickerLayout, DatePickerLayoutFacts, Prepared};
use gpui::{AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Refineable, Size, Style, Window, size};

/// Full border-box measurements supplied by the editable presentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatePickerAutoMetrics {
    pub inline_width: Pixels,
    pub clear_width: Pixels,
    pub inline_height: Pixels,
    pub stacked_height: Pixels,
    pub min_width: Pixels,
}
impl DatePickerAutoMetrics {
    pub(super) fn validate(self) {
        assert!([self.inline_width, self.inline_height, self.stacked_height].into_iter().all(|value| value.as_f32().is_finite() && value > Pixels::ZERO), "DatePicker auto dimensions must be finite and positive");
        assert!(self.min_width.as_f32().is_finite() && self.min_width >= Pixels::ZERO, "DatePicker minimum width must be finite and nonnegative");
        assert!(self.clear_width.as_f32().is_finite() && self.clear_width >= Pixels::ZERO, "DatePicker clear width must be finite and nonnegative");
    }
    pub(super) fn natural_width(self, clear_present: bool) -> Pixels {
        self.inline_width + if clear_present { self.clear_width } else { Pixels::ZERO }
    }
    pub(super) fn resolve(self, width: Pixels, clear_present: bool) -> DatePickerLayout {
        if width + gpui::px(0.5) < self.natural_width(clear_present) { DatePickerLayout::Stacked } else { DatePickerLayout::Inline }
    }
    pub(super) fn measure(self, known: Size<Option<Pixels>>, available: Size<AvailableSpace>, clear_present: bool) -> Size<Pixels> {
        let natural = self.natural_width(clear_present).max(self.min_width);
        let width = known.width.unwrap_or_else(|| match available.width {
            AvailableSpace::Definite(width) => width.min(natural).max(self.min_width),
            AvailableSpace::MinContent => self.min_width,
            AvailableSpace::MaxContent => natural,
        });
        let height = match self.resolve(width, clear_present) {
            DatePickerLayout::Inline => self.inline_height,
            DatePickerLayout::Stacked => self.stacked_height,
            DatePickerLayout::Auto => unreachable!("auto metrics resolve to a concrete layout"),
        };
        size(width, known.height.unwrap_or(height))
    }
}

pub(super) struct AutoDatePicker {
    pub(super) picker: Option<DatePicker>,
    pub(super) prepared: Option<Prepared>,
    pub(super) metrics: DatePickerAutoMetrics,
    pub(super) clear_present: bool,
    pub(super) style: gpui::StyleRefinement,
}
impl IntoElement for AutoDatePicker {
    type Element = Self;
    fn into_element(self) -> Self { self }
}
impl Element for AutoDatePicker {
    type RequestLayoutState = ();
    type PrepaintState = Option<(AnyElement, DatePickerLayoutFacts)>;
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, _: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.refine(&self.style);
        // Metrics already include the presentation's border and padding.
        style.padding = Default::default();
        style.border_widths = Default::default();
        if style.align_self.is_none() { style.align_self = Some(gpui::AlignSelf::FlexStart); }
        if self.style.min_size.width.is_none() { style.min_size.width = self.metrics.min_width.into(); }
        let metrics = self.metrics;
        let clear_present = self.clear_present;
        (window.request_measured_layout(style, move |known, available, _, _| metrics.measure(known, available, clear_present)), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Self::PrepaintState {
        let mut picker = self.picker.take()?;
        let prepared = self.prepared.take().expect("auto DatePicker must retain its prepared state");
        let facts = DatePickerLayoutFacts { layout: self.metrics.resolve(bounds.size.width, self.clear_present), available_width: bounds.size.width };
        picker.layout = facts.layout;
        picker.style.margin = Default::default();
        picker.style.inset = Default::default();
        picker.style.size.width = Some(bounds.size.width.into());
        let mut child = window.with_element_context(facts, |window| picker.render_prepared(prepared, facts, window, cx));
        window.with_element_context(facts, |window| {
            child.layout_as_root(bounds.size.map(AvailableSpace::Definite), window, cx);
            child.prepaint_at(bounds.origin, window, cx);
        });
        Some((child, facts))
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), state: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        if let Some((child, facts)) = state { window.with_element_context(*facts, |window| child.paint(window, cx)); }
    }
}
