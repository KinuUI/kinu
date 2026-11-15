use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, Entity, GlobalElementId,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels,
    Refineable, RenderOnce, Role, Size, StatefulInteractiveElement, Style, StyleRefinement, Styled,
    Window, div, px,
};

/// The visible and collapsed values of an application-owned navigation trail.
///
/// Values retain their original order. `leading` is the first step; `trailing`
/// follows the collapsed middle. A presentation can expose `hidden` in an
/// existing menu or switch the trail to its expanded presentation.
pub struct BreadcrumbParts<T> {
    pub leading: Option<T>,
    pub hidden: Vec<T>,
    pub trailing: Vec<T>,
}

type Measure<T> = Box<dyn Fn(&T, &mut Window, &mut App) -> AnyElement>;
type Present<T> = Box<dyn FnOnce(BreadcrumbParts<T>, &mut Window, &mut App) -> AnyElement>;
type EllipsisMeasure = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
#[derive(Clone, Copy)]
enum CollapseStrategy {
    Overflow,
    Middle,
}

struct LabelState {
    truncated: bool,
}

/// Measured label visibility owned by the current window and its rendering view.
#[derive(Clone)]
pub struct BreadcrumbLabelHandle {
    state: Entity<LabelState>,
}
impl BreadcrumbLabelHandle {
    pub fn is_truncated(&self, cx: &App) -> bool {
        self.state.read(cx).truncated
    }
}

/// A one-line label that registers whether its actual shaped text was cut.
#[derive(IntoElement)]
pub struct BreadcrumbLabel {
    id: ElementId,
    text: gpui::SharedString,
    handle: BreadcrumbLabelHandle,
    style: StyleRefinement,
}
impl BreadcrumbLabel {
    pub fn new(
        id: impl Into<ElementId>,
        text: impl Into<gpui::SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let id = id.into();
        let state = window.use_keyed_state((id.clone(), "breadcrumb-label"), cx, |_, _| {
            LabelState { truncated: false }
        });
        Self {
            id,
            text: text.into(),
            handle: BreadcrumbLabelHandle { state },
            style: StyleRefinement::default(),
        }
    }
    pub fn handle(&self) -> BreadcrumbLabelHandle {
        self.handle.clone()
    }
}
impl Styled for BreadcrumbLabel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for BreadcrumbLabel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = self.text.clone();
        let state = self.handle.state;
        let mut label = div()
            .id(self.id)
            .min_w_0()
            .truncate()
            .child(self.text)
            .on_prepainted(move |bounds, window, cx| {
                let style = window.text_style();
                let width = window
                    .text_system()
                    .layout_line(
                        &text,
                        style.font_size.to_pixels(window.rem_size()),
                        &[style.to_run(text.len())],
                        None,
                    )
                    .width;
                let truncated = width > bounds.size.width + px(0.5);
                state.update(cx, |state, cx| {
                    if state.truncated != truncated {
                        state.truncated = truncated;
                        cx.notify();
                    }
                });
            });
        label.style().refine(&self.style);
        label
    }
}

/// An owned breadcrumb collection with native, width-dependent middle collapse.
///
/// Measurement slots contain presentation only: they are laid out but never
/// prepainted or painted, so they register neither input nor accessibility.
/// The presentation slot receives the final collection before its first paint.
/// Native links and menu controls belong in that presentation slot.
#[derive(IntoElement)]
pub struct Breadcrumb<T: 'static> {
    id: ElementId,
    items: Vec<T>,
    measure: Measure<T>,
    present: Present<T>,
    ellipsis: Option<EllipsisMeasure>,
    strategy: CollapseStrategy,
    label: gpui::SharedString,
    style: StyleRefinement,
}
impl<T: 'static> Breadcrumb<T> {
    pub fn new<M: IntoElement, P: IntoElement>(
        id: impl Into<ElementId>,
        items: impl IntoIterator<Item = T>,
        measure: impl Fn(&T, &mut Window, &mut App) -> M + 'static,
        present: impl FnOnce(BreadcrumbParts<T>, &mut Window, &mut App) -> P + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            items: items.into_iter().collect(),
            measure: Box::new(move |item, window, cx| measure(item, window, cx).into_any_element()),
            present: Box::new(move |parts, window, cx| {
                present(parts, window, cx).into_any_element()
            }),
            ellipsis: None,
            strategy: CollapseStrategy::Overflow,
            label: "Breadcrumb".into(),
            style: StyleRefinement::default(),
        }
    }
    /// Enables automatic collapse, measuring the actual collapsed control width.
    /// The first step, the last link and the current page always remain visible.
    pub fn collapse<M: IntoElement>(
        mut self,
        measure_ellipsis: impl Fn(&mut Window, &mut App) -> M + 'static,
    ) -> Self {
        self.strategy = CollapseStrategy::Overflow;
        self.ellipsis = Some(Box::new(move |window, cx| {
            measure_ellipsis(window, cx).into_any_element()
        }));
        self
    }
    /// Keeps the first and final two values visible, presenting the middle through the collapsed slot.
    pub fn collapse_middle<M: IntoElement>(
        self,
        measure_ellipsis: impl Fn(&mut Window, &mut App) -> M + 'static,
    ) -> Self {
        let mut this = self.collapse(measure_ellipsis);
        this.strategy = CollapseStrategy::Middle;
        this
    }
    pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.label = label.into();
        self
    }
}
impl<T: 'static> Styled for Breadcrumb<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl<T: 'static> RenderOnce for Breadcrumb<T> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut root = div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(self.label)
            .w_full()
            .min_w_0();
        root.style().refine(&self.style);
        root.child(BreadcrumbSurface {
            items: Some(self.items),
            measure: self.measure,
            present: Some(self.present),
            ellipsis: self.ellipsis,
            strategy: self.strategy,
        })
    }
}

fn hidden_count(widths: &[Pixels], available: Pixels, ellipsis: Option<Pixels>) -> usize {
    assert!(
        f32::from(available).is_finite() && available >= px(0.),
        "Breadcrumb available width must be finite and nonnegative"
    );
    assert!(
        widths
            .iter()
            .all(|width| f32::from(*width).is_finite() && *width >= px(0.)),
        "Breadcrumb item widths must be finite and nonnegative"
    );
    let Some(ellipsis) = ellipsis else {
        return 0;
    };
    assert!(
        f32::from(ellipsis).is_finite() && ellipsis >= px(0.),
        "Breadcrumb collapsed width must be finite and nonnegative"
    );
    let total = widths
        .iter()
        .copied()
        .fold(px(0.), |sum, width| sum + width);
    if total <= available + px(0.5) {
        return 0;
    }
    let mut shown = total + ellipsis;
    let mut hidden = 0;
    while hidden < widths.len().saturating_sub(3) && shown > available + px(0.5) {
        shown -= widths[1 + hidden];
        hidden += 1;
    }
    hidden
}

struct BreadcrumbSurface<T: 'static> {
    items: Option<Vec<T>>,
    measure: Measure<T>,
    present: Option<Present<T>>,
    ellipsis: Option<EllipsisMeasure>,
    strategy: CollapseStrategy,
}
struct Measurements {
    widths: Vec<Pixels>,
    ellipsis: Option<Pixels>,
}
impl<T: 'static> Element for BreadcrumbSurface<T> {
    type RequestLayoutState = Measurements;
    type PrepaintState = AnyElement;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Measurements) {
        let available = Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let mut height = px(0.);
        let widths: Vec<Pixels> = self
            .items
            .as_ref()
            .expect("breadcrumb items before prepaint")
            .iter()
            .map(|item| {
                let mut measurement = (self.measure)(item, window, cx);
                let size = measurement.layout_as_root(available, window, cx);
                height = height.max(size.height);
                size.width
            })
            .collect();
        let ellipsis = self.ellipsis.as_ref().map(|measure| {
            let mut element = measure(window, cx);
            let size = element.layout_as_root(available, window, cx);
            height = height.max(size.height);
            size.width
        });
        let mut style = Style::default();
        style.size.height = height.into();
        let intrinsic_width =
            if matches!(self.strategy, CollapseStrategy::Middle) && widths.len() > 3 {
                widths[0]
                    + widths[widths.len() - 2]
                    + widths[widths.len() - 1]
                    + ellipsis.expect("middle collapse requires a measured control")
            } else {
                widths
                    .iter()
                    .copied()
                    .fold(px(0.), |sum, width| sum + width)
            };
        (
            window.request_measured_layout(style, move |known, available, _, _| {
                let width = known.width.unwrap_or_else(|| match available.width {
                    AvailableSpace::Definite(max) => intrinsic_width.min(max),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => intrinsic_width,
                });
                Size::new(width, known.height.unwrap_or(height))
            }),
            Measurements { widths, ellipsis },
        )
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        measurements: &mut Measurements,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let count = match self.strategy {
            CollapseStrategy::Middle => measurements.widths.len().saturating_sub(3),
            CollapseStrategy::Overflow => hidden_count(
                &measurements.widths,
                bounds.size.width,
                measurements.ellipsis,
            ),
        };
        let mut items = self
            .items
            .take()
            .expect("breadcrumb items consumed once")
            .into_iter();
        let leading = items.next();
        let hidden = items.by_ref().take(count).collect();
        let trailing = items.collect();
        let present = self
            .present
            .take()
            .expect("breadcrumb presentation consumed once");
        let mut child = present(
            BreadcrumbParts {
                leading,
                hidden,
                trailing,
            },
            window,
            cx,
        );
        child.layout_as_root(bounds.size.map(AvailableSpace::Definite), window, cx);
        child.prepaint_at(bounds.origin, window, cx);
        child
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Measurements,
        child: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}
impl<T: 'static> IntoElement for BreadcrumbSurface<T> {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

#[cfg(test)]
mod tests;
