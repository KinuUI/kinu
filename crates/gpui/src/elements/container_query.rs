//! A container query element, in the spirit of CSS container queries.
//! The element's own size is determined solely by its style and the space
//! offered by its parent.

use refineable::Refineable as _;
use std::{cell::Cell, rc::Rc};

use crate::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Size, Style, StyleRefinement, Styled,
    Window, relative,
};

/// Construct a container query element with the given render callback.
/// The callback receives the size the element was assigned during layout and
/// returns the contents to display within it.
///
/// By default the element fills its parent (equivalent to `.size_full()`);
/// use the [`Styled`] methods to size it differently. Because the contents
/// don't exist until after layout, they cannot influence the element's size.
///
/// # Example
///
/// ```
/// # use gpui::{container_query, div, px, IntoElement, ParentElement};
/// container_query(|size, _window, _cx| {
///     if size.width < px(240.) {
///         div().child("Narrow layout")
///     } else {
///         div().child("Wide layout")
///     }
/// });
/// ```
pub fn container_query<E>(
    render: impl 'static + FnOnce(Size<Pixels>, &mut Window, &mut App) -> E,
) -> ContainerQuery
where
    E: IntoElement,
{
    let mut base_style = StyleRefinement::default();
    base_style.size.width = Some(relative(1.).into());
    base_style.size.height = Some(relative(1.).into());

    ContainerQuery {
        render: Some(Box::new(|size, window, cx| {
            render(size, window, cx).into_any_element()
        })),
        style: base_style,
    }
}

/// A container query element, created with [`container_query`].
pub struct ContainerQuery {
    render: Option<Box<dyn FnOnce(Size<Pixels>, &mut Window, &mut App) -> AnyElement>>,
    style: StyleRefinement,
}

impl Element for ContainerQuery {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.refine(&self.style);
        let layout_id = window.request_layout(style, [], cx);
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let render = self.render.take()?;
        let mut child = render(bounds.size, window, cx);
        child.layout_as_root(bounds.size.map(AvailableSpace::Definite), window, cx);
        child.prepaint_at(bounds.origin, window, cx);
        Some(child)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = prepaint {
            child.paint(window, cx);
        }
    }
}

impl IntoElement for ContainerQuery {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Styled for ContainerQuery {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Selects content by this container's assigned inline width while retaining its natural height.
///
/// The narrow branch is used strictly below `breakpoint`. Both branches participate in layout
/// construction, but only the selected branch is prepainted, painted, or registered for input and
/// accessibility. Width defaults to the containing block; do not give this element a shrink-to-fit
/// width that depends on the selected branch. Unlike [`container_query`], the selected child's
/// natural height participates in the enclosing layout before any element is prepainted.
pub fn intrinsic_container_query(
    breakpoint: Pixels,
    narrow: impl IntoElement,
    wide: impl IntoElement,
) -> IntrinsicContainerQuery {
    assert!(
        breakpoint.0.is_finite() && breakpoint >= Pixels::ZERO,
        "intrinsic container query breakpoint must be finite and nonnegative: {breakpoint:?}"
    );
    let mut style = StyleRefinement::default();
    style.size.width = Some(relative(1.).into());
    IntrinsicContainerQuery {
        breakpoint,
        narrow: narrow.into_any_element(),
        wide: wide.into_any_element(),
        selected_narrow: Rc::new(Cell::new(false)),
        style,
    }
}

/// An inline-size query whose chosen child's natural height contributes to its parent.
pub struct IntrinsicContainerQuery {
    breakpoint: Pixels,
    narrow: AnyElement,
    wide: AnyElement,
    selected_narrow: Rc<Cell<bool>>,
    style: StyleRefinement,
}

impl Element for IntrinsicContainerQuery {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let narrow = window.with_id("intrinsic-narrow", |window| {
            self.narrow.request_layout(window, cx)
        });
        let wide = window.with_id("intrinsic-wide", |window| {
            self.wide.request_layout(window, cx)
        });
        let mut style = Style::default();
        style.refine(&self.style);
        let layout = window.request_layout(style, [wide], cx);
        window.register_intrinsic_container_query(
            layout,
            self.breakpoint,
            narrow,
            wide,
            self.selected_narrow.clone(),
        );
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.selected_narrow.get() {
            window.with_id("intrinsic-narrow", |window| {
                self.narrow.prepaint(window, cx)
            });
        } else {
            window.with_id("intrinsic-wide", |window| self.wide.prepaint(window, cx));
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.selected_narrow.get() {
            window.with_id("intrinsic-narrow", |window| self.narrow.paint(window, cx));
        } else {
            window.with_id("intrinsic-wide", |window| self.wide.paint(window, cx));
        }
    }
}

impl IntoElement for IntrinsicContainerQuery {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Styled for IntrinsicContainerQuery {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
