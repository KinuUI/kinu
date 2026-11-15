use crate::{
    AbsoluteLength, App, Bounds, DefiniteLength, Edges, GridTemplate, LayoutConstraints, Length,
    Pixels, Point, Size, Style, Window, point, size,
    util::{
        ceil_to_device_pixel, round_half_toward_zero, round_stroke_to_device_pixel,
        round_to_device_pixel,
    },
};
use collections::{FxHashMap, FxHashSet};
use std::{cell::Cell, fmt::Debug, ops::Range, rc::Rc};
use taffy::{
    TaffyTree, TraversePartialTree as _,
    geometry::{Point as TaffyPoint, Rect as TaffyRect, Size as TaffySize},
    prelude::{max_content, min_content},
    style::AvailableSpace as TaffyAvailableSpace,
    tree::NodeId,
};

#[cfg(feature = "stacker")]
type StackSafe<T> = stacksafe::StackSafe<T>;
#[cfg(not(feature = "stacker"))]
type StackSafe<T> = T;

type MeasureFn =
    dyn FnMut(Size<Option<Pixels>>, Size<AvailableSpace>, &mut Window, &mut App) -> Size<Pixels>;
type NodeMeasureFn = StackSafe<Box<MeasureFn>>;

struct NodeContext {
    measure: NodeMeasureFn,
}

struct IntrinsicContainerQuery {
    breakpoint: Pixels,
    narrow: LayoutId,
    wide: LayoutId,
    selected_narrow: Rc<Cell<bool>>,
}
struct LayoutMaximumBaseline {
    style: taffy::Style,
    additional_maximum: Option<Size<Pixels>>,
    minimum: Size<Option<Pixels>>,
    maximum: Size<Option<Pixels>>,
    preferred: Size<Option<Pixels>>,
}

pub(crate) struct ScrollLayoutGeometry {
    pub bounds: Bounds<Pixels>,
    pub max_offset: Point<Pixels>,
    pub children: Vec<Bounds<Pixels>>,
    pub overflow: Point<crate::Overflow>,
}

pub struct TaffyLayoutEngine {
    taffy: TaffyTree<NodeContext>,
    absolute_layout_bounds: FxHashMap<LayoutId, Bounds<Pixels>>,
    /// Unrounded absolute border-box top-left per-node coordinate in device pixels.
    absolute_outer_origins: FxHashMap<LayoutId, Point<f32>>,
    computed_layouts: FxHashSet<LayoutId>,
    maximum_baselines: FxHashMap<LayoutId, LayoutMaximumBaseline>,
    layout_bounds_scratch_space: Vec<LayoutId>,
    intrinsic_queries: FxHashMap<LayoutId, IntrinsicContainerQuery>,
    sticky_insets: FxHashMap<LayoutId, Edges<Length>>,
}

pub(crate) fn scroll_max_offset(
    content: Size<Pixels>,
    padding: Size<Pixels>,
    viewport: Size<Pixels>,
) -> Point<Pixels> {
    Point::from(content + padding - viewport)
        .map(|value| Pixels(((value.0 * 100.).round() / 100.).max(0.)))
}

fn constrained_layout_style(
    mut style: taffy::Style,
    constraints: LayoutConstraints,
    additional_maximum: Option<Size<Pixels>>,
    scale_factor: f32,
) -> taffy::Style {
    use taffy::style::LengthPercentageAuto;
    fn resolved(value: LengthPercentageAuto, containing: f32) -> Option<f32> {
        value
            .resolve_to_option(containing, |_, _| {
                panic!("GPUI does not emit calc() layout constraints")
            })
            .map(|value| value.max(0.))
    }
    fn smallest(left: Option<f32>, right: Option<f32>) -> Option<f32> {
        match (left, right) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (left, right) => left.or(right),
        }
    }
    fn axis(
        user_min: LengthPercentageAuto,
        user_max: LengthPercentageAuto,
        minimum: Option<Pixels>,
        maximum: Option<Pixels>,
        additional: Option<Pixels>,
        containing: Pixels,
        scale: f32,
    ) -> (LengthPercentageAuto, LengthPercentageAuto) {
        let containing = containing.0 * scale;
        let maximum = smallest(
            resolved(user_max, containing),
            smallest(
                maximum.map(|v| v.0 * scale),
                additional.map(|v| v.0 * scale),
            ),
        );
        let minimum = match (resolved(user_min, containing), minimum) {
            (Some(user), Some(dynamic)) => Some(user.max(dynamic.0 * scale)),
            (user, dynamic) => user.or(dynamic.map(|v| v.0 * scale)),
        }
        .map(|minimum| maximum.map_or(minimum, |maximum| minimum.min(maximum)));
        (
            minimum.map_or(LengthPercentageAuto::auto(), LengthPercentageAuto::length),
            maximum.map_or(LengthPercentageAuto::auto(), LengthPercentageAuto::length),
        )
    }
    let containing = constraints.containing_block;
    assert!(
        containing.width.0.is_finite()
            && containing.height.0.is_finite()
            && containing.width.0 >= 0.
            && containing.height.0 >= 0.,
        "layout containing block must be finite and nonnegative: {containing:?}"
    );
    for value in [
        constraints.minimum.width,
        constraints.minimum.height,
        constraints.maximum.width,
        constraints.maximum.height,
    ]
    .into_iter()
    .flatten()
    {
        assert!(
            value.0.is_finite() && value.0 >= 0.,
            "layout constraint must be finite and nonnegative: {constraints:?}"
        );
    }
    (style.min_size.width, style.max_size.width) = axis(
        style.min_size.width,
        style.max_size.width,
        constraints.minimum.width,
        constraints.maximum.width,
        additional_maximum.map(|v| v.width),
        containing.width,
        scale_factor,
    );
    (style.min_size.height, style.max_size.height) = axis(
        style.min_size.height,
        style.max_size.height,
        constraints.minimum.height,
        constraints.maximum.height,
        additional_maximum.map(|v| v.height),
        containing.height,
        scale_factor,
    );
    style
}

fn preferred_layout_style(
    mut style: taffy::Style,
    preferred: Size<Option<Pixels>>,
    scale_factor: f32,
) -> taffy::Style {
    use taffy::style::{CompactLength, Dimension};
    for (dimension, preferred) in [
        (&mut style.size.width, preferred.width),
        (&mut style.size.height, preferred.height),
    ] {
        if dimension.tag() == CompactLength::AUTO_TAG {
            if let Some(preferred) = preferred {
                *dimension = Dimension::length(round_to_device_pixel(preferred.0, scale_factor));
            }
        }
    }
    style
}

fn nonnegative_layout_maximum(maximum: Size<Pixels>) -> Size<Pixels> {
    assert!(
        maximum.width.0.is_finite() && maximum.height.0.is_finite(),
        "layout maximum must have finite dimensions: {maximum:?}"
    );
    maximum.map(|value| Pixels(value.0.max(0.)))
}

fn limited_layout_style(
    style: taffy::Style,
    maximum: Size<Pixels>,
    containing_block: Size<Pixels>,
    scale_factor: f32,
) -> taffy::Style {
    constrained_layout_style(
        style,
        LayoutConstraints {
            minimum: size(None, None),
            maximum: nonnegative_layout_maximum(maximum).map(Some),
            containing_block,
        },
        None,
        scale_factor,
    )
}

const EXPECT_MESSAGE: &str = "we should avoid taffy layout errors by construction if possible";

impl TaffyLayoutEngine {
    pub fn new() -> Self {
        let mut taffy = TaffyTree::new();
        taffy.disable_rounding();
        TaffyLayoutEngine {
            taffy,
            absolute_layout_bounds: FxHashMap::default(),
            absolute_outer_origins: FxHashMap::default(),
            computed_layouts: FxHashSet::default(),
            maximum_baselines: FxHashMap::default(),
            layout_bounds_scratch_space: Vec::new(),
            intrinsic_queries: FxHashMap::default(),
            sticky_insets: FxHashMap::default(),
        }
    }

    pub fn clear(&mut self) {
        self.taffy.clear();
        self.absolute_layout_bounds.clear();
        self.absolute_outer_origins.clear();
        self.computed_layouts.clear();
        self.maximum_baselines.clear();
        self.intrinsic_queries.clear();
        self.sticky_insets.clear();
    }

    pub(crate) fn register_intrinsic_container_query(
        &mut self,
        layout: LayoutId,
        breakpoint: Pixels,
        narrow: LayoutId,
        wide: LayoutId,
        selected_narrow: Rc<Cell<bool>>,
    ) {
        assert!(
            breakpoint.0.is_finite() && breakpoint >= Pixels::ZERO,
            "intrinsic container query breakpoint must be finite and nonnegative: {breakpoint:?}"
        );
        self.intrinsic_queries.insert(
            layout,
            IntrinsicContainerQuery {
                breakpoint,
                narrow,
                wide,
                selected_narrow,
            },
        );
    }

    pub fn request_layout(
        &mut self,
        style: Style,
        rem_size: Pixels,
        scale_factor: f32,
        children: &[LayoutId],
    ) -> LayoutId {
        let taffy_style = style.to_taffy(rem_size, scale_factor);

        let layout: LayoutId = if children.is_empty() {
            self.taffy
                .new_leaf(taffy_style)
                .expect(EXPECT_MESSAGE)
                .into()
        } else {
            self.taffy
                // This is safe because LayoutId is repr(transparent) to taffy::tree::NodeId.
                .new_with_children(taffy_style, LayoutId::to_taffy_slice(children))
                .expect(EXPECT_MESSAGE)
                .into()
        };
        for child in children {
            if self.absolute_layout_bounds.contains_key(child) {
                self.invalidate_bounds(*child);
            }
        }
        if style.position == crate::Position::Sticky {
            self.sticky_insets.insert(layout, style.inset);
        }
        layout
    }

    pub fn request_measured_layout(
        &mut self,
        style: Style,
        rem_size: Pixels,
        scale_factor: f32,
        measure: impl FnMut(
            Size<Option<Pixels>>,
            Size<AvailableSpace>,
            &mut Window,
            &mut App,
        ) -> Size<Pixels>
        + 'static,
    ) -> LayoutId {
        let taffy_style = style.to_taffy(rem_size, scale_factor);
        let measure = Box::new(measure) as Box<MeasureFn>;
        #[cfg(feature = "stacker")]
        let measure = StackSafe::new(measure);

        let layout: LayoutId = self
            .taffy
            .new_leaf_with_context(taffy_style, NodeContext { measure })
            .expect(EXPECT_MESSAGE)
            .into();
        if style.position == crate::Position::Sticky {
            self.sticky_insets.insert(layout, style.inset);
        }
        layout
    }

    pub(crate) fn is_sticky(&self, id: LayoutId) -> bool {
        self.sticky_insets.contains_key(&id)
    }

    pub(crate) fn sticky_geometry(
        &mut self,
        id: LayoutId,
        scale_factor: f32,
    ) -> Option<(Edges<Length>, Bounds<Pixels>)> {
        let insets = self.sticky_insets.get(&id)?.clone();
        let parent = LayoutId(self.taffy.parent(id.0)?);
        let geometry = self.scroll_layout_geometry(parent, scale_factor);
        let layout = self.taffy.layout(parent.0).expect(EXPECT_MESSAGE);
        let overflow = self.taffy.style(parent.0).expect(EXPECT_MESSAGE).overflow;
        let mut bounds = geometry.bounds;
        let leading = point(
            Pixels((layout.border.left + layout.padding.left) / scale_factor),
            Pixels((layout.border.top + layout.padding.top) / scale_factor),
        );
        bounds.origin += leading;
        bounds.size = size(
            Pixels((layout.content_box_width() / scale_factor).max(0.)),
            Pixels((layout.content_box_height() / scale_factor).max(0.)),
        );
        let end = geometry
            .children
            .iter()
            .fold(bounds.bottom_right(), |end, child| {
                end.max(&child.bottom_right())
            });
        if matches!(
            overflow.x,
            taffy::Overflow::Scroll | taffy::Overflow::Hidden
        ) {
            bounds.size.width = end.x - bounds.origin.x;
        }
        if matches!(
            overflow.y,
            taffy::Overflow::Scroll | taffy::Overflow::Hidden
        ) {
            bounds.size.height = end.y - bounds.origin.y;
        }
        let own_bounds = self.layout_bounds(id, scale_factor);
        let margins = self.taffy.layout(id.0).expect(EXPECT_MESSAGE).margin;
        let margin = Edges {
            top: Pixels(margins.top / scale_factor),
            right: Pixels(margins.right / scale_factor),
            bottom: Pixels(margins.bottom / scale_factor),
            left: Pixels(margins.left / scale_factor),
        };
        // CSS Position 3's position box uses margins reduced at a containing-block edge.
        // Return border-box limits so the visual sticky solver need not reconstruct margins.
        let effective = Edges {
            top: margin.top.min(own_bounds.top() - margin.top - bounds.top()),
            right: margin
                .right
                .min(bounds.right() - own_bounds.right() - margin.right),
            bottom: margin
                .bottom
                .min(bounds.bottom() - own_bounds.bottom() - margin.bottom),
            left: margin
                .left
                .min(own_bounds.left() - margin.left - bounds.left()),
        };
        bounds.origin += point(effective.left, effective.top);
        bounds.size.width =
            (bounds.size.width - effective.left - effective.right).max(Pixels::ZERO);
        bounds.size.height =
            (bounds.size.height - effective.top - effective.bottom).max(Pixels::ZERO);
        Some((insets, bounds))
    }

    /// Treats any `auto` dimension of the given node's style as filling `size`.
    ///
    /// This is applied to window roots before layout so they behave like the
    /// root element on the web, which stretches to fill the initial containing
    /// block (the viewport) unless given an explicit size. Explicitly styled
    /// dimensions are preserved.
    pub fn stretch_auto_size_to_fill(
        &mut self,
        id: LayoutId,
        size: Size<Pixels>,
        scale_factor: f32,
    ) {
        let style = self.taffy.style(id.0).expect(EXPECT_MESSAGE);
        let stretch_width = style.size.width.is_auto();
        let stretch_height = style.size.height.is_auto();
        if !stretch_width && !stretch_height {
            return;
        }
        let mut style = style.clone();
        if stretch_width {
            style.size.width =
                taffy::style::Dimension::length(round_to_device_pixel(size.width.0, scale_factor));
        }
        if stretch_height {
            style.size.height =
                taffy::style::Dimension::length(round_to_device_pixel(size.height.0, scale_factor));
        }
        self.taffy.set_style(id.0, style).expect(EXPECT_MESSAGE);
    }

    fn layout_maximum_baseline(&mut self, id: LayoutId) -> &mut LayoutMaximumBaseline {
        self.maximum_baselines
            .entry(id)
            .or_insert_with(|| LayoutMaximumBaseline {
                style: self.taffy.style(id.0).expect(EXPECT_MESSAGE).clone(),
                additional_maximum: None,
                minimum: size(None, None),
                maximum: size(None, None),
                preferred: size(None, None),
            })
    }

    /// Adds a hard border-box limit without relaxing an existing maximum.
    /// Percentage constraints resolve against this definite containing block.
    /// Minimum dimensions are capped too, so the hard limit wins conflicts.
    pub fn constrain_layout(&mut self, id: LayoutId, maximum: Size<Pixels>, scale_factor: f32) {
        let style = self.taffy.style(id.0).expect(EXPECT_MESSAGE).clone();
        let style = limited_layout_style(style, maximum, maximum, scale_factor);
        // Capture the original relative style before any hard cap resolves it.
        let baseline = self.layout_maximum_baseline(id);
        let maximum = nonnegative_layout_maximum(maximum);
        baseline.additional_maximum = Some(match baseline.additional_maximum {
            Some(previous) => size(
                previous.width.min(maximum.width),
                previous.height.min(maximum.height),
            ),
            None => maximum,
        });
        self.taffy.set_style(id.0, style).expect(EXPECT_MESSAGE);
        self.invalidate_bounds(id);
    }

    /// Replaces only this node's dynamic maximum, retaining its user limits.
    pub fn set_layout_maximum(
        &mut self,
        id: LayoutId,
        maximum: Size<Pixels>,
        containing_block: Size<Pixels>,
        scale_factor: f32,
    ) {
        let minimum = self
            .maximum_baselines
            .get(&id)
            .map_or(size(None, None), |baseline| baseline.minimum);
        self.set_layout_constraints(
            id,
            LayoutConstraints {
                minimum,
                maximum: nonnegative_layout_maximum(maximum).map(Some),
                containing_block,
            },
            scale_factor,
        );
    }

    /// Replaces dynamic minimums and maximums, keeping original user constraints.
    pub fn set_layout_constraints(
        &mut self,
        id: LayoutId,
        constraints: LayoutConstraints,
        scale_factor: f32,
    ) {
        let baseline = self.layout_maximum_baseline(id);
        let style = constrained_layout_style(
            preferred_layout_style(baseline.style.clone(), baseline.preferred, scale_factor),
            constraints,
            baseline.additional_maximum,
            scale_factor,
        );
        baseline.minimum = constraints.minimum;
        baseline.maximum = constraints.maximum;
        self.taffy.set_style(id.0, style).expect(EXPECT_MESSAGE);
        self.invalidate_bounds(id);
    }

    /// Replaces preferred dimensions for user-auto axes while retaining all bounds.
    pub fn set_layout_preferred_size(
        &mut self,
        id: LayoutId,
        preferred: Size<Option<Pixels>>,
        containing_block: Size<Pixels>,
        scale_factor: f32,
    ) {
        for value in [preferred.width, preferred.height].into_iter().flatten() {
            assert!(
                value.0.is_finite() && value.0 >= 0.,
                "layout preferred size must be finite and nonnegative: {preferred:?}"
            );
        }
        let baseline = self.layout_maximum_baseline(id);
        baseline.preferred = preferred;
        let constraints = LayoutConstraints {
            minimum: baseline.minimum,
            maximum: baseline.maximum,
            containing_block,
        };
        self.set_layout_constraints(id, constraints, scale_factor);
    }

    /// Computes the same scroll range as an ordinary Div, before prepaint.
    pub fn layout_scroll_max_offset(&mut self, id: LayoutId, scale_factor: f32) -> Point<Pixels> {
        self.scroll_layout_geometry(id, scale_factor).max_offset
    }

    pub(crate) fn scroll_layout_geometry(
        &mut self,
        id: LayoutId,
        scale_factor: f32,
    ) -> ScrollLayoutGeometry {
        fn overflow(value: taffy::Overflow) -> crate::Overflow {
            match value {
                taffy::Overflow::Visible => crate::Overflow::Visible,
                taffy::Overflow::Hidden | taffy::Overflow::Clip => crate::Overflow::Hidden,
                taffy::Overflow::Scroll => crate::Overflow::Scroll,
            }
        }
        let children = self.taffy.children(id.0).expect(EXPECT_MESSAGE);
        let bounds = self.layout_bounds(id, scale_factor);
        let children = children
            .into_iter()
            .map(|child| self.layout_bounds(LayoutId(child), scale_factor))
            .collect::<Vec<_>>();
        let content = if children.is_empty() {
            bounds.size
        } else {
            let mut minimum = Point::new(Pixels::MAX, Pixels::MAX);
            let mut maximum = Point::default();
            for child in &children {
                minimum = minimum.min(&child.origin);
                maximum = maximum.max(&child.bottom_right());
            }
            Size::from(maximum - minimum)
        };
        let padding = self.taffy.layout(id.0).expect(EXPECT_MESSAGE).padding;
        let padding = size(
            Pixels((padding.left + padding.right) / scale_factor),
            Pixels((padding.top + padding.bottom) / scale_factor),
        );
        let style = self.taffy.style(id.0).expect(EXPECT_MESSAGE);
        ScrollLayoutGeometry {
            bounds,
            max_offset: scroll_max_offset(content, padding, bounds.size),
            children,
            overflow: point(overflow(style.overflow.x), overflow(style.overflow.y)),
        }
    }

    fn invalidate_bounds(&mut self, id: LayoutId) {
        let stack = &mut self.layout_bounds_scratch_space;
        stack.push(id);
        while let Some(id) = stack.pop() {
            self.absolute_layout_bounds.remove(&id);
            self.absolute_outer_origins.remove(&id);
            stack.extend(
                self.taffy
                    .children(id.into())
                    .expect(EXPECT_MESSAGE)
                    .into_iter()
                    .map(LayoutId::from),
            );
        }
    }

    // Used to understand performance
    #[allow(dead_code)]
    fn count_all_children(&self, parent: LayoutId) -> anyhow::Result<u32> {
        let mut count = 0;

        for child in self.taffy.children(parent.0)? {
            // Count this child.
            count += 1;

            // Count all of this child's children.
            count += self.count_all_children(LayoutId(child))?
        }

        Ok(count)
    }

    // Used to understand performance
    #[allow(dead_code)]
    fn max_depth(&self, depth: u32, parent: LayoutId) -> anyhow::Result<u32> {
        println!(
            "{parent:?} at depth {depth} has {} children",
            self.taffy.child_count(parent.0)
        );

        let mut max_child_depth = 0;

        for child in self.taffy.children(parent.0)? {
            max_child_depth = std::cmp::max(max_child_depth, self.max_depth(0, LayoutId(child))?);
        }

        Ok(depth + 1 + max_child_depth)
    }

    // Used to understand performance
    #[allow(dead_code)]
    fn get_edges(&self, parent: LayoutId) -> anyhow::Result<Vec<(LayoutId, LayoutId)>> {
        let mut edges = Vec::new();

        for child in self.taffy.children(parent.0)? {
            edges.push((parent, LayoutId(child)));

            edges.extend(self.get_edges(LayoutId(child))?);
        }

        Ok(edges)
    }

    #[cfg_attr(feature = "stacker", stacksafe::stacksafe)]
    pub fn compute_layout(
        &mut self,
        id: LayoutId,
        available_space: Size<AvailableSpace>,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Leaving this here until we have a better instrumentation approach.
        // println!("Laying out {} children", self.count_all_children(id)?);
        // println!("Max layout depth: {}", self.max_depth(0, id)?);

        // Output the edges (branches) of the tree in Mermaid format for visualization.
        // println!("Edges:");
        // for (a, b) in self.get_edges(id)? {
        //     println!("N{} --> N{}", u64::from(a), u64::from(b));
        // }
        //

        if !self.computed_layouts.insert(id) {
            self.invalidate_bounds(id);
        }

        let scale_factor = window.scale_factor();

        let transform = |v: AvailableSpace| match v {
            AvailableSpace::Definite(pixels) => {
                AvailableSpace::Definite(Pixels(pixels.0 * scale_factor))
            }
            AvailableSpace::MinContent => AvailableSpace::MinContent,
            AvailableSpace::MaxContent => AvailableSpace::MaxContent,
        };
        let available_space = size(
            transform(available_space.width),
            transform(available_space.height),
        );

        let query_pass_limit = self.intrinsic_queries.len() + 1;
        for pass in 0..=query_pass_limit {
            self.taffy
                .compute_layout_with_measure(
                    id.into(),
                    available_space.into(),
                    |inputs, _id, node_context, style| {
                        taffy::compute_leaf_layout(
                            inputs,
                            style,
                            |_, _| panic!("GPUI does not emit calc() layout lengths"),
                            |known_dimensions, available_space| {
                                let Some(node_context) = node_context else {
                                    return taffy::geometry::Size::default();
                                };

                                let known_dimensions = Size {
                                    width: known_dimensions.width.map(|e| Pixels(e / scale_factor)),
                                    height: known_dimensions
                                        .height
                                        .map(|e| Pixels(e / scale_factor)),
                                };

                                let available_space: Size<AvailableSpace> = available_space.into();
                                let untransform = |ev: AvailableSpace| match ev {
                                    AvailableSpace::Definite(pixels) => {
                                        AvailableSpace::Definite(Pixels(pixels.0 / scale_factor))
                                    }
                                    AvailableSpace::MinContent => AvailableSpace::MinContent,
                                    AvailableSpace::MaxContent => AvailableSpace::MaxContent,
                                };
                                let available_space = size(
                                    untransform(available_space.width),
                                    untransform(available_space.height),
                                );

                                let measured_size: Size<Pixels> = (node_context.measure)(
                                    known_dimensions,
                                    available_space,
                                    window,
                                    cx,
                                );
                                snap_measured_size_to_device_pixels(measured_size, scale_factor)
                                    .into()
                            },
                        )
                    },
                )
                .expect(EXPECT_MESSAGE);

            if !self.resolve_intrinsic_queries(id, scale_factor) {
                return;
            }
            self.invalidate_bounds(id);
            assert!(
                pass < query_pass_limit,
                "intrinsic container queries did not converge; queried width must not depend on a selected child's intrinsic width"
            );
        }
    }

    fn resolve_intrinsic_queries(&mut self, id: LayoutId, scale_factor: f32) -> bool {
        let mut changed = false;
        for (query_id, query) in &self.intrinsic_queries {
            // Inactive alternatives and other independently laid out roots do not query.
            let mut ancestor = Some(query_id.0);
            let mut contained = false;
            while let Some(current) = ancestor {
                if current == id.0 {
                    contained = true;
                    break;
                }
                ancestor = self.taffy.parent(current);
            }
            if !contained {
                continue;
            }
            let width = self
                .taffy
                .layout(query_id.0)
                .expect(EXPECT_MESSAGE)
                .size
                .width
                / scale_factor;
            let narrow = width < query.breakpoint.0;
            if narrow != query.selected_narrow.get() {
                let child = if narrow { query.narrow } else { query.wide };
                self.taffy
                    .set_children(query_id.0, &[child.0])
                    .expect(EXPECT_MESSAGE);
                query.selected_narrow.set(narrow);
                changed = true;
            }
        }
        changed
    }

    // Pixel snapping
    //
    // Painting primitives at non-integer pixel coordinates produces blurry
    // output. Pixel snapping converts layout coordinates into integer
    // device-pixel coordinates so painted edges land exactly on physical
    // pixel boundaries.
    //
    // Non-integer coordinates can arise for several reasons, including:
    //   - flex distribution, percentages, centering, and text measurement
    //     can produce fractional element sizes and positions;
    //   - at fractional scale factors (for example 125% or 150%), integer
    //     logical-pixel values can map to non-integer device-pixel values.
    //
    // We pixel-snap by rounding in device-pixel space, after multiplying
    // by `scale_factor`, so that snapping targets physical pixels. Bounds
    // are divided by `scale_factor` before being returned to GPUI.
    //
    // Midpoints are rounded toward zero. This is a stylistic choice: a
    // 1-logical-pixel line at 150% scale should render as 1 dp rather than
    // 2 dp.
    //
    // Pixel snapping is done in two phases:
    //
    //  1. Pre-layout metric snapping. Before Taffy computes layout, all
    //     authored absolute lengths are rounded in `to_taffy`. This
    //     includes borders, padding, gaps, and explicit sizes.
    //     Custom-measured leaf nodes have their measured sizes rounded up
    //     to integer device-pixel lengths.
    //
    //  2. Post-layout edge snapping. After Taffy resolves the tree, layout
    //     relationships such as flex shares, grid tracks, percentages, and
    //     centering can produce new fractional edge positions. Boxes now
    //     have edges in absolute coordinates, and snapping must decide
    //     where those edges land on the device-pixel grid.
    //
    // Ideally, post-layout snapping would satisfy:
    //
    //  - Edge closure. Two raw layout edges at the same absolute position
    //    should snap to the same pixel column.
    //  - Translation stability. A component's internal geometry should not
    //    change when it moves to a new absolute position.
    //
    // These goals are in tension because rounding is not associative.
    // The simple local schemes make different tradeoffs:
    //
    //  - Absolute edge rounding gives each window coordinate one answer,
    //    so coincident edges always close globally. But a span's snapped
    //    length is `round(far) - round(near)`, which may change by 1 dp
    //    as its absolute origin moves.
    //
    //  - Parent-relative edge rounding rounds each child inside its
    //    parent's coordinate space. This guarantees translation stability,
    //    but a shared edge reached through different parents can
    //    accumulate different rounding, causing non-closure between
    //    cousins.
    //
    //  - Length rounding rounds each width, height, and thickness
    //    independently and then places boxes from those rounded lengths.
    //    Sizes stay stable under translation, but neighboring boxes derive
    //    their shared boundary from different sources, so closure is not
    //    guaranteed.
    //
    // We apply absolute edge rounding for each element's outer box in
    // post-layout rounding to preserve closure. Border and padding widths
    // are not touched by post-layout rounding; they keep their pre-layout
    // rounded value so that they remain stable under translation.
    //
    // This gives both closure and translation stability in the case that
    // all local metrics are integer device-pixel lengths. Pre-layout
    // rounding covers that in most cases. The exception is metrics
    // resolved by layout relationships, such as percentages. Outer box
    // edges will still close globally, and painted border widths are still
    // snapped independently, but the raw content-box origin can carry a
    // 1dp residual into descendants.

    pub fn layout_bounds(&mut self, id: LayoutId, scale_factor: f32) -> Bounds<Pixels> {
        if let Some(layout) = self.absolute_layout_bounds.get(&id).cloned() {
            return layout;
        }

        let layout = self.taffy.layout(id.into()).expect(EXPECT_MESSAGE);
        let layout_location = layout.location;
        let layout_size = layout.size;
        let parent = self.taffy.parent(id.0);

        let absolute_outer_origin = match parent {
            Some(parent_id) => {
                let parent_id = LayoutId::from(parent_id);
                self.layout_bounds(parent_id, scale_factor);
                let parent_origin = *self
                    .absolute_outer_origins
                    .get(&parent_id)
                    .expect("parent absolute outer origin should be cached");
                parent_origin + Point::from(layout_location)
            }
            None => Point::from(layout_location),
        };
        self.absolute_outer_origins
            .insert(id, absolute_outer_origin);

        let absolute_far = absolute_outer_origin + Point::from(Size::from(layout_size));
        let snapped_bounds = Bounds::from_corners(
            absolute_outer_origin.map(round_half_toward_zero),
            absolute_far.map(round_half_toward_zero),
        );

        let bounds = (snapped_bounds / scale_factor).map(Pixels);
        self.absolute_layout_bounds.insert(id, bounds);
        bounds
    }
}

/// A unique identifier for a layout node, generated when requesting a layout from Taffy
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(transparent)]
pub struct LayoutId(NodeId);

impl LayoutId {
    fn to_taffy_slice(node_ids: &[Self]) -> &[taffy::NodeId] {
        // SAFETY: LayoutId is repr(transparent) to taffy::tree::NodeId.
        unsafe { std::mem::transmute::<&[LayoutId], &[taffy::NodeId]>(node_ids) }
    }
}

impl std::hash::Hash for LayoutId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        u64::from(self.0).hash(state);
    }
}

impl From<NodeId> for LayoutId {
    fn from(node_id: NodeId) -> Self {
        Self(node_id)
    }
}

impl From<LayoutId> for NodeId {
    fn from(layout_id: LayoutId) -> NodeId {
        layout_id.0
    }
}

fn snap_measured_size_to_device_pixels(size: Size<Pixels>, scale_factor: f32) -> Size<f32> {
    size.map(|d| ceil_to_device_pixel(d.0.max(0.0), scale_factor))
}

fn border_widths_to_taffy(
    widths: &Edges<AbsoluteLength>,
    rem_size: Pixels,
    scale_factor: f32,
) -> TaffyRect<taffy::style::LengthPercentage> {
    let snap = |w: &AbsoluteLength| {
        taffy::style::LengthPercentage::length(round_stroke_to_device_pixel(
            w.to_pixels(rem_size).0,
            scale_factor,
        ))
    };
    TaffyRect {
        top: snap(&widths.top),
        right: snap(&widths.right),
        bottom: snap(&widths.bottom),
        left: snap(&widths.left),
    }
}

trait ToTaffy<Output> {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> Output;
}

impl ToTaffy<taffy::style::Style> for Style {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> taffy::style::Style {
        use taffy::style_helpers::{fr, length, minmax, repeat};

        fn to_grid_line(
            placement: &Range<crate::GridPlacement>,
        ) -> taffy::Line<taffy::GridPlacement> {
            taffy::Line {
                start: placement.start.into(),
                end: placement.end.into(),
            }
        }

        fn to_grid_repeat<T: taffy::style::CheapCloneStr>(
            unit: &Option<GridTemplate>,
            fraction: Option<f32>,
        ) -> Vec<taffy::GridTemplateComponent<T>> {
            let fraction = fraction.unwrap_or(1.);
            assert!(
                fraction.is_finite() && fraction >= 0.,
                "grid track fraction must be finite and nonnegative: {fraction}"
            );
            unit.map(|template| {
                match template.min_size {
                    // grid-template-*: repeat(<number>, minmax(0, 1fr));
                    crate::GridTemplateMinSize::Zero => {
                        vec![repeat(
                            template.repeat,
                            vec![minmax(length(0.0_f32), fr(fraction))],
                        )]
                    }
                    // grid-template-*: repeat(<number>, minmax(min-content, 1fr));
                    crate::GridTemplateMinSize::MinContent => {
                        vec![repeat(
                            template.repeat,
                            vec![minmax(min_content(), fr(fraction))],
                        )]
                    }
                    // grid-template-*: repeat(<number>, minmax(0, max-content))
                    crate::GridTemplateMinSize::MaxContent => {
                        vec![repeat(
                            template.repeat,
                            vec![minmax(length(0.0_f32), max_content())],
                        )]
                    }
                }
            })
            .unwrap_or_default()
        }

        taffy::style::Style {
            display: self.display.into(),
            overflow: self.overflow.into(),
            scrollbar_width: self.scrollbar_width.to_taffy(rem_size, scale_factor),
            position: self.position.into(),
            inset: if self.position == crate::Position::Sticky {
                taffy::geometry::Rect {
                    top: taffy::style::LengthPercentageAuto::auto(),
                    right: taffy::style::LengthPercentageAuto::auto(),
                    bottom: taffy::style::LengthPercentageAuto::auto(),
                    left: taffy::style::LengthPercentageAuto::auto(),
                }
            } else {
                self.inset.to_taffy(rem_size, scale_factor)
            },
            size: self.size.to_taffy(rem_size, scale_factor),
            min_size: self.min_size.to_taffy(rem_size, scale_factor),
            max_size: self.max_size.to_taffy(rem_size, scale_factor),
            aspect_ratio: self.aspect_ratio,
            margin: self.margin.to_taffy(rem_size, scale_factor),
            padding: self.padding.to_taffy(rem_size, scale_factor),
            border: border_widths_to_taffy(&self.border_widths, rem_size, scale_factor),
            align_items: self.align_items.map(|x| x.into()),
            align_self: self.align_self.map(|x| x.into()),
            align_content: self.align_content.map(|x| x.into()),
            justify_content: self.justify_content.map(|x| x.into()),
            gap: self.gap.to_taffy(rem_size, scale_factor),
            flex_direction: self.flex_direction.into(),
            flex_wrap: self.flex_wrap.into(),
            flex_basis: self.flex_basis.to_taffy(rem_size, scale_factor),
            flex_grow: self.flex_grow,
            flex_shrink: self.flex_shrink,
            grid_template_rows: to_grid_repeat(&self.grid_rows, self.grid_row_fraction),
            grid_template_columns: to_grid_repeat(&self.grid_cols, None),
            grid_row: self
                .grid_location
                .as_ref()
                .map(|location| to_grid_line(&location.row))
                .unwrap_or_default(),
            grid_column: self
                .grid_location
                .as_ref()
                .map(|location| to_grid_line(&location.column))
                .unwrap_or_default(),
            ..Default::default()
        }
    }
}

impl ToTaffy<f32> for AbsoluteLength {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> f32 {
        round_to_device_pixel(self.to_pixels(rem_size).0, scale_factor)
    }
}

impl ToTaffy<taffy::style::LengthPercentageAuto> for Length {
    fn to_taffy(
        &self,
        rem_size: Pixels,
        scale_factor: f32,
    ) -> taffy::prelude::LengthPercentageAuto {
        match self {
            Length::Definite(length) => length.to_taffy(rem_size, scale_factor),
            Length::Auto => taffy::prelude::LengthPercentageAuto::auto(),
        }
    }
}

impl ToTaffy<taffy::style::Dimension> for Length {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> taffy::prelude::Dimension {
        match self {
            Length::Definite(length) => length.to_taffy(rem_size, scale_factor),
            Length::Auto => taffy::prelude::Dimension::auto(),
        }
    }
}

impl ToTaffy<taffy::style::LengthPercentage> for DefiniteLength {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> taffy::style::LengthPercentage {
        match self {
            DefiniteLength::Absolute(length) => length.to_taffy(rem_size, scale_factor),
            DefiniteLength::Fraction(fraction) => {
                taffy::style::LengthPercentage::percent(*fraction)
            }
        }
    }
}

impl ToTaffy<taffy::style::LengthPercentageAuto> for DefiniteLength {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> taffy::style::LengthPercentageAuto {
        match self {
            DefiniteLength::Absolute(length) => length.to_taffy(rem_size, scale_factor),
            DefiniteLength::Fraction(fraction) => {
                taffy::style::LengthPercentageAuto::percent(*fraction)
            }
        }
    }
}

impl ToTaffy<taffy::style::Dimension> for DefiniteLength {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> taffy::style::Dimension {
        match self {
            DefiniteLength::Absolute(length) => length.to_taffy(rem_size, scale_factor),
            DefiniteLength::Fraction(fraction) => taffy::style::Dimension::percent(*fraction),
        }
    }
}

impl ToTaffy<taffy::style::LengthPercentage> for AbsoluteLength {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> taffy::style::LengthPercentage {
        taffy::style::LengthPercentage::length(self.to_taffy(rem_size, scale_factor))
    }
}

impl ToTaffy<taffy::style::LengthPercentageAuto> for AbsoluteLength {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> taffy::style::LengthPercentageAuto {
        taffy::style::LengthPercentageAuto::length(self.to_taffy(rem_size, scale_factor))
    }
}

impl ToTaffy<taffy::style::Dimension> for AbsoluteLength {
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> taffy::style::Dimension {
        taffy::style::Dimension::length(self.to_taffy(rem_size, scale_factor))
    }
}

impl<T, T2> From<TaffyPoint<T>> for Point<T2>
where
    T: Into<T2>,
    T2: Clone + Debug + Default + PartialEq,
{
    fn from(point: TaffyPoint<T>) -> Point<T2> {
        Point {
            x: point.x.into(),
            y: point.y.into(),
        }
    }
}

impl<T, T2> From<Point<T>> for TaffyPoint<T2>
where
    T: Into<T2> + Clone + Debug + Default + PartialEq,
{
    fn from(val: Point<T>) -> Self {
        TaffyPoint {
            x: val.x.into(),
            y: val.y.into(),
        }
    }
}

impl<T, U> ToTaffy<TaffySize<U>> for Size<T>
where
    T: ToTaffy<U> + Clone + Debug + Default + PartialEq,
{
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> TaffySize<U> {
        TaffySize {
            width: self.width.to_taffy(rem_size, scale_factor),
            height: self.height.to_taffy(rem_size, scale_factor),
        }
    }
}

impl<T, U> ToTaffy<TaffyRect<U>> for Edges<T>
where
    T: ToTaffy<U> + Clone + Debug + Default + PartialEq,
{
    fn to_taffy(&self, rem_size: Pixels, scale_factor: f32) -> TaffyRect<U> {
        TaffyRect {
            top: self.top.to_taffy(rem_size, scale_factor),
            right: self.right.to_taffy(rem_size, scale_factor),
            bottom: self.bottom.to_taffy(rem_size, scale_factor),
            left: self.left.to_taffy(rem_size, scale_factor),
        }
    }
}

impl<T, U> From<TaffySize<T>> for Size<U>
where
    T: Into<U>,
    U: Clone + Debug + Default + PartialEq,
{
    fn from(taffy_size: TaffySize<T>) -> Self {
        Size {
            width: taffy_size.width.into(),
            height: taffy_size.height.into(),
        }
    }
}

impl<T, U> From<Size<T>> for TaffySize<U>
where
    T: Into<U> + Clone + Debug + Default + PartialEq,
{
    fn from(size: Size<T>) -> Self {
        TaffySize {
            width: size.width.into(),
            height: size.height.into(),
        }
    }
}

/// The space available for an element to be laid out in
#[derive(Copy, Clone, Default, Debug, Eq, PartialEq)]
pub enum AvailableSpace {
    /// The amount of space available is the specified number of pixels
    Definite(Pixels),
    /// The amount of space available is indefinite and the node should be laid out under a min-content constraint
    #[default]
    MinContent,
    /// The amount of space available is indefinite and the node should be laid out under a max-content constraint
    MaxContent,
}

impl AvailableSpace {
    /// Returns a `Size` with both width and height set to `AvailableSpace::MinContent`.
    ///
    /// This function is useful when you want to create a `Size` with the minimum content constraints
    /// for both dimensions.
    ///
    /// # Examples
    ///
    /// ```
    /// use gpui::AvailableSpace;
    /// let min_content_size = AvailableSpace::min_size();
    /// assert_eq!(min_content_size.width, AvailableSpace::MinContent);
    /// assert_eq!(min_content_size.height, AvailableSpace::MinContent);
    /// ```
    pub const fn min_size() -> Size<Self> {
        Size {
            width: Self::MinContent,
            height: Self::MinContent,
        }
    }
}

impl From<AvailableSpace> for TaffyAvailableSpace {
    fn from(space: AvailableSpace) -> TaffyAvailableSpace {
        match space {
            AvailableSpace::Definite(Pixels(value)) => TaffyAvailableSpace::Definite(value),
            AvailableSpace::MinContent => TaffyAvailableSpace::MinContent,
            AvailableSpace::MaxContent => TaffyAvailableSpace::MaxContent,
        }
    }
}

impl From<TaffyAvailableSpace> for AvailableSpace {
    fn from(space: TaffyAvailableSpace) -> AvailableSpace {
        match space {
            TaffyAvailableSpace::Definite(value) => AvailableSpace::Definite(Pixels(value)),
            TaffyAvailableSpace::MinContent => AvailableSpace::MinContent,
            TaffyAvailableSpace::MaxContent => AvailableSpace::MaxContent,
        }
    }
}

impl From<Pixels> for AvailableSpace {
    fn from(pixels: Pixels) -> Self {
        AvailableSpace::Definite(pixels)
    }
}

impl From<Size<Pixels>> for Size<AvailableSpace> {
    fn from(size: Size<Pixels>) -> Self {
        Size {
            width: AvailableSpace::Definite(size.width),
            height: AvailableSpace::Definite(size.height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_child_bounds_follow_the_first_layout_of_its_new_parent() {
        for scale in [1., 2.] {
            let mut engine=TaffyLayoutEngine::new();
            let child=engine.request_layout(Style {
                size:size(crate::relative(1.).into(),Pixels(20.).into()),
                ..Style::default()
            },Pixels(16.),scale,&[]);
            engine.taffy.compute_layout(child.0,taffy::geometry::Size {
                width:taffy::style::AvailableSpace::Definite(100.*scale),
                height:taffy::style::AvailableSpace::MaxContent,
            }).unwrap();
            let measured=engine.layout_bounds(child,scale);
            assert_eq!(measured.size.width,Pixels(100.));
            let parent=engine.request_layout(Style {
                display:crate::Display::Block,
                size:size(Pixels(200.).into(),Pixels(50.).into()),
                padding:Edges::all(Pixels(10.).into()),
                ..Style::default()
            },Pixels(16.),scale,&[child]);
            engine.taffy.compute_layout(parent.0,taffy::geometry::Size {
                width:taffy::style::AvailableSpace::Definite(200.*scale),
                height:taffy::style::AvailableSpace::MaxContent,
            }).unwrap();
            let actual=engine.layout_bounds(child,scale);
            assert_eq!(actual.origin,point(Pixels(10.),Pixels(10.)),"A reused measurement must follow the new parent's padding at scale {scale}");
            assert_eq!(actual.size.width,Pixels(180.),"A percentage child must use the final parent width at scale {scale}");
        }
    }

    fn compute_intrinsic_layout(
        engine: &mut TaffyLayoutEngine,
        root: LayoutId,
        width: f32,
        scale: f32,
    ) {
        let available = taffy::geometry::Size {
            width: taffy::style::AvailableSpace::Definite(width * scale),
            height: taffy::style::AvailableSpace::MaxContent,
        };
        for _ in 0..=engine.intrinsic_queries.len() + 1 {
            engine.taffy.compute_layout(root.0, available).unwrap();
            if !engine.resolve_intrinsic_queries(root, scale) {
                engine.invalidate_bounds(root);
                return;
            }
        }
        panic!("test query did not converge");
    }

    #[test]
    fn grid_fraction_uses_current_intrinsic_height_and_preserves_legacy_template() {
        use crate::Styled;
        for style in [
            crate::div()
                .grid_rows_fraction(1, 0.5)
                .grid_rows(2)
                .style()
                .clone(),
            crate::div()
                .grid_rows_fraction(1, 0.5)
                .grid_rows_min_content(2)
                .style()
                .clone(),
            crate::div()
                .grid_rows_fraction(1, 0.5)
                .grid_rows_max_content(2)
                .style()
                .clone(),
        ] {
            assert_eq!(style.grid_row_fraction, Some(1.));
            assert_eq!(style.grid_rows.as_ref().unwrap().repeat, 2);
        }
        for scale in [1., 2.] {
            for (fraction, natural_height) in [(0., 100.), (0.5, 100.), (1., 100.), (0.5, 160.)] {
                let mut engine = TaffyLayoutEngine::new();
                let child = engine.request_layout(
                    Style {
                        size: size(Length::Auto, Pixels(natural_height).into()),
                        min_size: size(Length::Auto, Pixels::ZERO.into()),
                        ..Style::default()
                    },
                    Pixels(16.),
                    scale,
                    &[],
                );
                let root = engine.request_layout(
                    Style {
                        display: crate::Display::Grid,
                        size: size(Pixels(300.).into(), Length::Auto),
                        grid_rows: Some(GridTemplate {
                            repeat: 1,
                            min_size: crate::GridTemplateMinSize::Zero,
                        }),
                        grid_row_fraction: Some(fraction),
                        ..Style::default()
                    },
                    Pixels(16.),
                    scale,
                    &[child],
                );
                compute_intrinsic_layout(&mut engine, root, 300., scale);
                assert_eq!(
                    engine.layout_bounds(root, scale).size.height,
                    Pixels(natural_height * fraction)
                );
            }
            let legacy = Style {
                grid_rows: Some(GridTemplate {
                    repeat: 1,
                    min_size: crate::GridTemplateMinSize::Zero,
                }),
                ..Style::default()
            };
            let explicit = Style {
                grid_row_fraction: Some(1.),
                ..legacy.clone()
            };
            let legacy: taffy::Style = legacy.to_taffy(Pixels(16.), scale);
            let explicit: taffy::Style = explicit.to_taffy(Pixels(16.), scale);
            assert_eq!(legacy.grid_template_rows, explicit.grid_template_rows);
        }
    }

    #[test]
    fn intrinsic_width_query_reflows_parent_height_in_the_same_layout_at_both_scales() {
        for scale in [1., 2.] {
            let mut engine = TaffyLayoutEngine::new();
            let narrow = engine.request_layout(
                Style {
                    size: size(Length::Auto, Pixels(80.).into()),
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[],
            );
            let wide = engine.request_layout(
                Style {
                    size: size(Length::Auto, Pixels(40.).into()),
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[],
            );
            let query = engine.request_layout(
                Style {
                    size: size(crate::relative(1.).into(), Length::Auto),
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[wide],
            );
            let selected = Rc::new(Cell::new(false));
            engine.register_intrinsic_container_query(
                query,
                Pixels(384.),
                narrow,
                wide,
                selected.clone(),
            );
            let sibling = engine.request_layout(
                Style {
                    size: size(Length::Auto, Pixels(20.).into()),
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[],
            );
            let parent = engine.request_layout(
                Style {
                    flex_direction: crate::FlexDirection::Column,
                    size: size(crate::relative(1.).into(), Length::Auto),
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[query, sibling],
            );
            for (width, height, is_narrow) in [
                (500., 60., false),
                (300., 100., true),
                (384., 60., false),
                (383., 100., true),
            ] {
                compute_intrinsic_layout(&mut engine, parent, width, scale);
                assert_eq!(
                    engine.layout_bounds(parent, scale).size.height,
                    Pixels(height)
                );
                assert_eq!(
                    engine.layout_bounds(sibling, scale).origin.y,
                    Pixels(height - 20.)
                );
                assert_eq!(selected.get(), is_narrow);
                assert_eq!(
                    engine.taffy.children(query.0).unwrap(),
                    vec![if is_narrow { narrow.0 } else { wide.0 }]
                );
            }
        }
    }

    #[test]
    fn sticky_insets_do_not_shift_flow_and_parent_geometry_includes_scroll_content() {
        for scale in [1., 2.] {
            let mut engine = TaffyLayoutEngine::new();
            let insets = Edges {
                top: crate::rems(1.).into(),
                left: crate::relative(0.1).into(),
                right: Length::Auto,
                bottom: Length::Auto,
            };
            let sticky = engine.request_layout(
                Style {
                    position: crate::Position::Sticky,
                    inset: insets.clone(),
                    size: size(Pixels(100.).into(), Pixels(30.).into()),
                    flex_shrink: 0.,
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[],
            );
            let sibling = engine.request_layout(
                Style {
                    size: size(Pixels(100.).into(), Pixels(170.).into()),
                    flex_shrink: 0.,
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[],
            );
            let parent = engine.request_layout(
                Style {
                    flex_direction: crate::FlexDirection::Column,
                    overflow: point(crate::Overflow::Hidden, crate::Overflow::Scroll),
                    size: size(Pixels(100.).into(), Pixels(80.).into()),
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[sticky, sibling],
            );
            compute_intrinsic_layout(&mut engine, parent, 100., scale);
            assert_eq!(engine.layout_bounds(sticky, scale).origin, Point::default());
            assert_eq!(engine.layout_bounds(sibling, scale).origin.y, Pixels(30.));
            let (stored, bounds) = engine.sticky_geometry(sticky, scale).unwrap();
            assert_eq!(stored, insets);
            assert_eq!(bounds.size, size(Pixels(100.), Pixels(200.)));
            engine.clear();
            assert!(engine.sticky_insets.is_empty());
        }
    }

    #[test]
    fn sticky_containing_box_excludes_border_padding_and_does_not_expand_clipped_overflow() {
        for scale in [1., 2.] {
            for overflow in [
                crate::Overflow::Scroll,
                crate::Overflow::Hidden,
                crate::Overflow::Clip,
            ] {
                let mut engine = TaffyLayoutEngine::new();
                let sticky = engine.request_layout(
                    Style {
                        position: crate::Position::Sticky,
                        size: size(Pixels(100.).into(), Pixels(30.).into()),
                        flex_shrink: 0.,
                        ..Style::default()
                    },
                    Pixels(16.),
                    scale,
                    &[],
                );
                let sibling = engine.request_layout(
                    Style {
                        size: size(Pixels(100.).into(), Pixels(170.).into()),
                        flex_shrink: 0.,
                        ..Style::default()
                    },
                    Pixels(16.),
                    scale,
                    &[],
                );
                let parent = engine.request_layout(
                    Style {
                        flex_direction: crate::FlexDirection::Column,
                        size: size(Pixels(144.).into(), Pixels(80.).into()),
                        padding: Edges::all(Pixels(10.).into()),
                        border_widths: Edges::all(Pixels(2.).into()),
                        overflow: point(overflow, overflow),
                        ..Style::default()
                    },
                    Pixels(16.),
                    scale,
                    &[sticky, sibling],
                );
                compute_intrinsic_layout(&mut engine, parent, 144., scale);
                let (_, bounds) = engine.sticky_geometry(sticky, scale).unwrap();
                assert_eq!(bounds.origin, point(Pixels(12.), Pixels(12.)));
                assert_eq!(bounds.size.width, Pixels(120.));
                assert_eq!(
                    bounds.size.height,
                    Pixels(if overflow == crate::Overflow::Clip {
                        56.
                    } else {
                        200.
                    })
                );
            }
        }
    }

    #[test]
    fn sticky_position_box_uses_effective_margins_for_padded_parent_release() {
        for scale in [1., 2.] {
            let mut engine = TaffyLayoutEngine::new();
            let sticky = engine.request_layout(
                Style {
                    position: crate::Position::Sticky,
                    size: size(Pixels(100.).into(), Pixels(30.).into()),
                    margin: Edges {
                        top: Pixels(10.).into(),
                        right: Pixels(8.).into(),
                        bottom: Pixels(20.).into(),
                        left: Pixels(-5.).into(),
                    },
                    flex_shrink: 0.,
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[],
            );
            let parent = engine.request_layout(
                Style {
                    size: size(Pixels(144.).into(), Pixels(200.).into()),
                    padding: Edges::all(Pixels(10.).into()),
                    border_widths: Edges::all(Pixels(2.).into()),
                    ..Style::default()
                },
                Pixels(16.),
                scale,
                &[sticky],
            );
            compute_intrinsic_layout(&mut engine, parent, 144., scale);
            let (_, limits) = engine.sticky_geometry(sticky, scale).unwrap();
            assert_eq!(limits.origin, point(Pixels(7.), Pixels(12.)));
            assert_eq!(limits.right(), Pixels(124.));
            assert_eq!(limits.bottom(), Pixels(168.));
            assert_eq!(
                limits.bottom() - engine.layout_bounds(sticky, scale).size.height,
                Pixels(138.),
                "bottom release excludes parent padding and the effective trailing margin"
            );
        }
    }

    #[test]
    fn intrinsic_flex_chip_contains_fixed_children_in_raw_taffy() {
        use taffy::prelude::*;
        let mut tree = TaffyTree::<()>::new();
        let label = tree
            .new_leaf(Style {
                size: Size {
                    width: length(50.),
                    height: length(16.),
                },
                ..Default::default()
            })
            .unwrap();
        let action = tree
            .new_leaf(Style {
                size: Size {
                    width: length(24.),
                    height: length(24.),
                },
                flex_shrink: 0.,
                margin: Rect {
                    left: length(-4.),
                    right: length(0.),
                    top: length(0.),
                    bottom: length(0.),
                },
                ..Default::default()
            })
            .unwrap();
        let chip = tree
            .new_with_children(
                Style {
                    display: Display::Flex,
                    size: Size {
                        width: auto(),
                        height: length(21.),
                    },
                    flex_shrink: 0.,
                    gap: Size {
                        width: length(4.),
                        height: length(4.),
                    },
                    padding: Rect {
                        left: length(6.),
                        right: length(0.),
                        top: length(0.),
                        bottom: length(0.),
                    },
                    align_items: Some(AlignItems::CENTER),
                    justify_content: Some(JustifyContent::CENTER),
                    ..Default::default()
                },
                &[label, action],
            )
            .unwrap();
        let input = tree
            .new_leaf(Style {
                size: Size {
                    width: auto(),
                    height: length(28.),
                },
                min_size: Size {
                    width: length(0.),
                    height: auto(),
                },
                flex_grow: 1.,
                flex_shrink: 1.,
                flex_basis: percent(0.),
                ..Default::default()
            })
            .unwrap();
        let root = tree
            .new_with_children(
                Style {
                    display: Display::Flex,
                    size: Size {
                        width: length(320.),
                        height: auto(),
                    },
                    min_size: Size {
                        width: auto(),
                        height: length(32.),
                    },
                    flex_wrap: FlexWrap::Wrap,
                    align_items: Some(AlignItems::CENTER),
                    gap: Size {
                        width: length(4.),
                        height: length(4.),
                    },
                    padding: Rect {
                        left: length(4.),
                        right: length(4.),
                        top: length(4.),
                        bottom: length(4.),
                    },
                    ..Default::default()
                },
                &[chip, input],
            )
            .unwrap();
        tree.compute_layout(
            root,
            Size {
                width: AvailableSpace::Definite(320.),
                height: AvailableSpace::Definite(200.),
            },
        )
        .unwrap();
        let chip = tree.layout(chip).unwrap();
        let input = tree.layout(input).unwrap();
        assert!(chip.size.width >= 80., "chip={chip:?}");
        assert!(input.location.x >= chip.location.x + chip.size.width);
    }
    #[test]
    fn hard_layout_limits_preserve_tighter_and_relative_maximums_at_display_scale() {
        let mut engine = TaffyLayoutEngine::new();
        let id = engine.request_layout(Style::default(), Pixels(16.), 2., &[]);
        let mut style = engine.taffy.style(id.0).unwrap().clone();
        style.max_size.width = taffy::style::LengthPercentageAuto::percent(0.5);
        style.max_size.height = taffy::style::LengthPercentageAuto::length(60.);
        style.min_size.height = taffy::style::LengthPercentageAuto::length(200.);
        engine.taffy.set_style(id.0, style).unwrap();
        engine.constrain_layout(id, crate::size(Pixels(100.), Pixels(50.)), 2.);
        let style = engine.taffy.style(id.0).unwrap();
        assert_eq!(
            style.max_size.width,
            taffy::style::LengthPercentageAuto::length(100.)
        );
        assert_eq!(
            style.max_size.height,
            taffy::style::LengthPercentageAuto::length(60.)
        );
        assert_eq!(
            style.min_size.height,
            taffy::style::LengthPercentageAuto::length(60.)
        );
    }

    #[test]
    fn atomic_layout_bounds_preserve_scaled_user_limits_and_signed_zero() {
        let mut style = taffy::Style::default();
        style.min_size.width = taffy::style::LengthPercentageAuto::percent(0.2);
        style.max_size.width = taffy::style::LengthPercentageAuto::percent(0.5);
        let constraints = LayoutConstraints {
            minimum: size(Some(Pixels(300.)), Some(Pixels(-0.))),
            maximum: size(None, Some(Pixels(0.))),
            containing_block: size(Pixels(800.), Pixels(600.)),
        };
        let bounded = constrained_layout_style(style.clone(), constraints, None, 2.);
        assert_eq!(
            bounded.min_size.width,
            taffy::style::LengthPercentageAuto::length(600.)
        );
        assert_eq!(
            bounded.max_size.width,
            taffy::style::LengthPercentageAuto::length(800.)
        );
        assert_eq!(bounded.min_size.height.into_raw().value(), 0.);
        assert_eq!(bounded.max_size.height.into_raw().value(), 0.);
        let capped = constrained_layout_style(
            style,
            constraints,
            Some(size(Pixels(250.), Pixels(100.))),
            2.,
        );
        assert_eq!(
            capped.min_size.width,
            taffy::style::LengthPercentageAuto::length(500.)
        );
        assert_eq!(
            capped.max_size.width,
            taffy::style::LengthPercentageAuto::length(500.)
        );
    }

    #[test]
    #[should_panic(expected = "layout constraint must be finite and nonnegative")]
    fn atomic_layout_bounds_reject_negative_minimums() {
        constrained_layout_style(
            taffy::Style::default(),
            LayoutConstraints {
                minimum: size(Some(Pixels(-1.)), None),
                maximum: size(None, None),
                containing_block: size(Pixels(800.), Pixels(600.)),
            },
            None,
            1.,
        );
    }

    #[test]
    #[should_panic(expected = "layout maximum must have finite dimensions")]
    fn hard_layout_bounds_reject_nonfinite_maximums() {
        limited_layout_style(
            taffy::Style::default(),
            size(Pixels(f32::NAN), Pixels(10.)),
            size(Pixels(800.), Pixels(600.)),
            1.,
        );
    }

    #[test]
    fn preferred_layout_hints_preserve_scaled_bounds_and_restore_auto_size() {
        let mut engine = TaffyLayoutEngine::new();
        let id = engine.request_layout(
            Style {
                min_size: size(crate::relative(0.2).into(), Length::Auto),
                max_size: size(crate::relative(0.5).into(), Length::Auto),
                ..Style::default()
            },
            Pixels(16.),
            2.,
            &[],
        );
        let containing = size(Pixels(800.), Pixels(600.));
        engine.set_layout_preferred_size(id, size(Some(Pixels(100.)), None), containing, 2.);
        let style = engine.taffy.style(id.0).unwrap();
        assert_eq!(style.size.width, taffy::Dimension::length(200.));
        assert_eq!(
            style.min_size.width,
            taffy::style::LengthPercentageAuto::length(320.)
        );
        assert_eq!(
            style.max_size.width,
            taffy::style::LengthPercentageAuto::length(800.)
        );
        engine.set_layout_constraints(
            id,
            LayoutConstraints {
                minimum: size(Some(Pixels(300.)), None),
                maximum: size(Some(Pixels(350.)), None),
                containing_block: containing,
            },
            2.,
        );
        engine.set_layout_preferred_size(id, size(None, None), containing, 2.);
        let style = engine.taffy.style(id.0).unwrap();
        assert_eq!(style.size.width, taffy::Dimension::auto());
        assert_eq!(
            style.min_size.width,
            taffy::style::LengthPercentageAuto::length(600.)
        );
        assert_eq!(
            style.max_size.width,
            taffy::style::LengthPercentageAuto::length(700.)
        );
    }

    #[test]
    fn border_widths_to_taffy_use_stroke_snapping() {
        let border_widths = Edges {
            top: Pixels(0.0).into(),
            right: Pixels(0.4).into(),
            bottom: Pixels(0.5).into(),
            left: Pixels(1.6).into(),
        };
        let taffy_border = border_widths_to_taffy(&border_widths, Pixels(16.0), 1.0);

        assert_eq!(
            taffy_border.top,
            taffy::style::LengthPercentage::length(0.0)
        );
        assert_eq!(
            taffy_border.right,
            taffy::style::LengthPercentage::length(1.0)
        );
        assert_eq!(
            taffy_border.bottom,
            taffy::style::LengthPercentage::length(1.0)
        );
        assert_eq!(
            taffy_border.left,
            taffy::style::LengthPercentage::length(2.0)
        );
    }
}
