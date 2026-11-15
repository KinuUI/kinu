use std::time::Duration;

use gpui::{Bounds, Edges, Pixels, Point, Size, point, px, size};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupSide {
    Top,
    Right,
    Bottom,
    Left,
}

impl PopupSide {
    fn opposite(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Right => Self::Left,
            Self::Bottom => Self::Top,
            Self::Left => Self::Right,
        }
    }

    fn is_vertical(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupAlign {
    Start,
    Center,
    End,
}

impl PopupAlign {
    fn opposite(self) -> Self {
        match self {
            Self::Start => Self::End,
            Self::Center => Self::Center,
            Self::End => Self::Start,
        }
    }
}

/// Collision handling is independent on the side and alignment axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupAxisCollision {
    Keep,
    Shift,
    /// Chooses the less obstructed side without detaching the popup from its anchor.
    Flip,
    FlipThenShift,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PopupPositionOptions {
    pub min_anchor_width: Option<Pixels>,
    pub side: PopupSide,
    pub align: PopupAlign,
    pub side_offset: Pixels,
    pub align_offset: Pixels,
    pub collision_padding: Edges<Pixels>,
    pub side_collision: PopupAxisCollision,
    pub align_collision: PopupAxisCollision,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PopupPosition {
    /// Window coordinates; no element scale or device-pixel conversion is applied.
    pub bounds: Bounds<Pixels>,
    pub side: PopupSide,
    pub align: PopupAlign,
    /// Cross-axis boundary size and main-axis room beyond the anchor and gap.
    /// Callers may constrain and remeasure content using these dimensions.
    pub available_size: Size<Pixels>,
    pub anchor_size: Size<Pixels>,
}

#[derive(Clone, Copy)]
pub(crate) struct PointerCorridor {
    trigger: Bounds<Pixels>,
    popup: Bounds<Pixels>,
    exit: Point<Pixels>,
    side: PopupSide,
    last: Option<(Point<Pixels>, Duration)>,
    landed: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CorridorDecision {
    Keep,
    KeepUntil(Duration),
    Close,
}
impl PointerCorridor {
    pub(crate) fn new(
        trigger: Bounds<Pixels>,
        popup: Bounds<Pixels>,
        side: PopupSide,
        exit: Point<Pixels>,
    ) -> Self {
        Self {
            trigger,
            popup,
            side,
            exit,
            last: None,
            landed: false,
        }
    }
    pub(crate) fn with_geometry(
        self,
        trigger: Bounds<Pixels>,
        popup: Bounds<Pixels>,
        side: PopupSide,
    ) -> Self {
        Self {
            trigger,
            popup,
            side,
            ..self
        }
    }
    pub(crate) fn landed(self) -> Self {
        Self {
            landed: true,
            ..self
        }
    }
    pub(crate) fn sample(self, cursor: Point<Pixels>, now: Duration) -> (Self, CorridorDecision) {
        let mut next = Self {
            last: Some((cursor, now)),
            ..self
        };
        if self.popup.contains(&cursor) {
            next.landed = true;
            return (next, CorridorDecision::Keep);
        }
        if self.trigger.contains(&cursor) {
            next.landed = false;
            return (next, CorridorDecision::Keep);
        }
        let opposite_exit = match self.side {
            PopupSide::Top => self.exit.y >= self.trigger.bottom() - px(1.),
            PopupSide::Bottom => self.exit.y <= self.trigger.top() + px(1.),
            PopupSide::Right => self.exit.x <= self.trigger.left() + px(1.),
            PopupSide::Left => self.exit.x >= self.trigger.right() - px(1.),
        };
        if opposite_exit {
            return (next, CorridorDecision::Close);
        }
        let taller = self.popup.size.height > self.trigger.size.height;
        let (top, bottom) = if taller {
            (self.trigger.top(), self.trigger.bottom())
        } else {
            (self.popup.top(), self.popup.bottom())
        };
        let wider = self.popup.size.width > self.trigger.size.width;
        let (left, right) = if wider {
            (self.trigger.left(), self.trigger.right())
        } else {
            (self.popup.left(), self.popup.right())
        };
        let (first, second) = match self.side {
            PopupSide::Top => (
                point(left, self.trigger.top() + px(1.)),
                point(right, self.popup.bottom() - px(1.)),
            ),
            PopupSide::Bottom => (
                point(left, self.popup.top() + px(1.)),
                point(right, self.trigger.bottom() - px(1.)),
            ),
            PopupSide::Right => (
                point(self.trigger.right() - px(1.), top),
                point(self.popup.left() + px(1.), bottom),
            ),
            PopupSide::Left => (
                point(self.popup.right() - px(1.), top),
                point(self.trigger.left() + px(1.), bottom),
            ),
        };
        let trough = Bounds::from_corners(
            point(first.x.min(second.x), first.y.min(second.y)),
            point(first.x.max(second.x), first.y.max(second.y)),
        );
        if trough.contains(&cursor) {
            return (next, CorridorDecision::Keep);
        }
        if self.landed {
            return (next, CorridorDecision::Close);
        }
        if let Some((last, previous_time)) = self.last {
            assert!(
                now >= previous_time,
                "pointer intent clock must be monotonic"
            );
            let elapsed = (now - previous_time).as_secs_f32() * 1000.;
            let dx = f32::from(cursor.x - last.x);
            let dy = f32::from(cursor.y - last.y);
            let threshold = elapsed * 0.1;
            if elapsed > 0. && dx * dx + dy * dy < threshold * threshold {
                return (next, CorridorDecision::Close);
            }
        }
        let buffer = px(0.5);
        let lower = self.exit.y > self.popup.center().y;
        let offset = if taller { buffer / 2. } else { buffer * 4. };
        let first_y = if taller || lower {
            self.exit.y + offset
        } else {
            self.exit.y - offset
        };
        let second_y = if taller || !lower {
            self.exit.y - offset
        } else {
            self.exit.y + offset
        };
        let quad = match self.side {
            PopupSide::Top | PopupSide::Bottom => {
                let right = self.exit.x > self.popup.center().x;
                let offset = if wider { buffer / 2. } else { buffer * 4. };
                let first_x = if wider || right {
                    self.exit.x + offset
                } else {
                    self.exit.x - offset
                };
                let second_x = if wider { self.exit.x - offset } else { first_x };
                let (apex, near, far) = match self.side {
                    PopupSide::Top => (
                        self.exit.y + buffer + px(1.),
                        self.popup.bottom() - buffer,
                        self.popup.top(),
                    ),
                    PopupSide::Bottom => (
                        self.exit.y - buffer,
                        self.popup.top() + buffer,
                        self.popup.bottom(),
                    ),
                    _ => unreachable!(),
                };
                let left_y = if right || wider { near } else { far };
                let right_y = if right && !wider { far } else { near };
                [
                    point(first_x, apex),
                    point(second_x, apex),
                    point(self.popup.left(), left_y),
                    point(self.popup.right(), right_y),
                ]
            }

            PopupSide::Right => {
                let near = self.popup.left() + buffer;
                let top_x = if lower || taller {
                    near
                } else {
                    self.popup.right()
                };
                let bottom_x = if lower && !taller {
                    self.popup.right()
                } else {
                    near
                };
                [
                    point(self.exit.x - buffer, first_y),
                    point(self.exit.x - buffer, second_y),
                    point(top_x, self.popup.top()),
                    point(bottom_x, self.popup.bottom()),
                ]
            }
            PopupSide::Left => {
                let near = self.popup.right() - buffer;
                let top_x = if lower || taller {
                    near
                } else {
                    self.popup.left()
                };
                let bottom_x = if lower && !taller {
                    self.popup.left()
                } else {
                    near
                };
                [
                    point(top_x, self.popup.top()),
                    point(bottom_x, self.popup.bottom()),
                    point(self.exit.x + buffer + px(1.), first_y),
                    point(self.exit.x + buffer + px(1.), second_y),
                ]
            }
        };
        if inside_quadrilateral(cursor, quad) {
            (
                next,
                CorridorDecision::KeepUntil(now + Duration::from_millis(40)),
            )
        } else {
            (next, CorridorDecision::Close)
        }
    }
}
fn inside_quadrilateral(cursor: Point<Pixels>, corners: [Point<Pixels>; 4]) -> bool {
    let mut inside = false;
    let (x, y) = (f32::from(cursor.x), f32::from(cursor.y));
    for index in 0..4 {
        let first = corners[index];
        let second = corners[(index + 1) % 4];
        let (x1, y1, x2, y2) = (
            f32::from(first.x),
            f32::from(first.y),
            f32::from(second.x),
            f32::from(second.y),
        );
        if (y1 >= y) != (y2 >= y) && x <= (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
            inside = !inside;
        }
    }
    inside
}

/// Resolves measured geometry without changing popup dimensions or selection.
///
/// Each axis only flips when its opposite has strictly less overflow. Ties keep
/// the requested placement. A popup larger than the padded boundary starts at
/// that boundary's leading edge when shifting is enabled. Offsets may be negative;
/// geometry and padding must be finite, and sizes and padding nonnegative.
pub(crate) fn resolve_position(
    anchor: Bounds<Pixels>,
    popup_size: Size<Pixels>,
    boundary: Bounds<Pixels>,
    options: PopupPositionOptions,
) -> PopupPosition {
    validate_bounds(anchor);
    validate_bounds(boundary);
    validate_size(popup_size);
    for padding in [
        options.collision_padding.top,
        options.collision_padding.right,
        options.collision_padding.bottom,
        options.collision_padding.left,
    ] {
        assert!(
            f32::from(padding).is_finite() && padding >= px(0.),
            "popup collision padding must be finite and nonnegative"
        );
    }
    assert!(
        f32::from(options.side_offset).is_finite(),
        "popup side offset must be finite"
    );
    assert!(
        f32::from(options.align_offset).is_finite(),
        "popup alignment offset must be finite"
    );

    let padding = options.collision_padding;
    let limits = Bounds::new(
        boundary.origin + point(padding.left, padding.top),
        size(
            (boundary.size.width - padding.left - padding.right).max(px(0.)),
            (boundary.size.height - padding.top - padding.bottom).max(px(0.)),
        ),
    );
    let mut side = options.side;
    let mut align = options.align;
    if matches!(
        options.side_collision,
        PopupAxisCollision::Flip | PopupAxisCollision::FlipThenShift
    ) {
        let candidate = side.opposite();
        let preferred = origin(anchor, popup_size, side, align, options);
        let alternative = origin(anchor, popup_size, candidate, align, options);
        if side_overflow(alternative, popup_size, limits, side.is_vertical())
            < side_overflow(preferred, popup_size, limits, side.is_vertical())
        {
            side = candidate;
        }
    }
    if matches!(
        options.align_collision,
        PopupAxisCollision::Flip | PopupAxisCollision::FlipThenShift
    ) {
        let candidate = align.opposite();
        let preferred = origin(anchor, popup_size, side, align, options);
        let alternative = origin(anchor, popup_size, side, candidate, options);
        if side_overflow(alternative, popup_size, limits, !side.is_vertical())
            < side_overflow(preferred, popup_size, limits, !side.is_vertical())
        {
            align = candidate;
        }
    }

    let mut popup_origin = origin(anchor, popup_size, side, align, options);
    if side.is_vertical() {
        if matches!(
            options.side_collision,
            PopupAxisCollision::Shift | PopupAxisCollision::FlipThenShift
        ) {
            popup_origin.y = shift(
                popup_origin.y,
                popup_size.height,
                limits.top(),
                limits.bottom(),
            );
        }
        if matches!(
            options.align_collision,
            PopupAxisCollision::Shift | PopupAxisCollision::FlipThenShift
        ) {
            popup_origin.x = shift(
                popup_origin.x,
                popup_size.width,
                limits.left(),
                limits.right(),
            );
        }
    } else {
        if matches!(
            options.side_collision,
            PopupAxisCollision::Shift | PopupAxisCollision::FlipThenShift
        ) {
            popup_origin.x = shift(
                popup_origin.x,
                popup_size.width,
                limits.left(),
                limits.right(),
            );
        }
        if matches!(
            options.align_collision,
            PopupAxisCollision::Shift | PopupAxisCollision::FlipThenShift
        ) {
            popup_origin.y = shift(
                popup_origin.y,
                popup_size.height,
                limits.top(),
                limits.bottom(),
            );
        }
    }

    let main_room = match side {
        PopupSide::Top => anchor.top() - limits.top() - options.side_offset,
        PopupSide::Right => limits.right() - anchor.right() - options.side_offset,
        PopupSide::Bottom => limits.bottom() - anchor.bottom() - options.side_offset,
        PopupSide::Left => anchor.left() - limits.left() - options.side_offset,
    };
    let available_size = if side.is_vertical() {
        size(
            limits.size.width,
            main_room.max(px(0.)).min(limits.size.height),
        )
    } else {
        size(
            main_room.max(px(0.)).min(limits.size.width),
            limits.size.height,
        )
    };
    PopupPosition {
        bounds: Bounds::new(popup_origin, popup_size),
        side,
        align,
        available_size,
        anchor_size: anchor.size,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScrollGrowthEdge {
    Top,
    Bottom,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScrollGrowthPhase {
    Growing,
    Capped,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScrollGrowth {
    pub edge: ScrollGrowthEdge,
    pub height: Pixels,
    pub phase: ScrollGrowthPhase,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ScrollOffsetAdjustment {
    Preserve,
    Start,
    End,
    Exact(Pixels),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScrollGrowthPlan {
    pub height: Pixels,
    pub phase: ScrollGrowthPhase,
    pub offset: ScrollOffsetAdjustment,
}
pub(super) const SCROLL_EDGE_TOLERANCE: Pixels = px(1.);

/// Converts bounded scrolling into growth until the surface reaches its cap.
/// A saturated surface leaves later scrolling, including subpixels, untouched.
pub(super) fn plan_scroll_growth(
    state: ScrollGrowth,
    cap: Pixels,
    scroll: Pixels,
    maximum: Pixels,
) -> ScrollGrowthPlan {
    assert!(
        [state.height, cap, scroll, maximum]
            .iter()
            .all(|value| f32::from(*value).is_finite() && f32::from(*value) >= 0.),
        "invalid growth geometry: {state:?}, cap={cap:?}, scroll={scroll:?}, maximum={maximum:?}"
    );
    assert!(
        f32::from(scroll) <= f32::from(maximum),
        "unbounded growth scroll {scroll:?}, maximum={maximum:?}"
    );
    if state.phase == ScrollGrowthPhase::Capped || cap == px(0.) || state.height > cap {
        return ScrollGrowthPlan {
            height: state.height.min(cap),
            phase: ScrollGrowthPhase::Capped,
            offset: ScrollOffsetAdjustment::Preserve,
        };
    }
    let diff = match state.edge {
        ScrollGrowthEdge::Top => maximum - scroll,
        ScrollGrowthEdge::Bottom => scroll,
    };
    if diff <= SCROLL_EDGE_TOLERANCE {
        let height = state.height + diff.clamp(px(0.), cap - state.height);
        return ScrollGrowthPlan {
            height,
            phase: if cap - height <= SCROLL_EDGE_TOLERANCE {
                ScrollGrowthPhase::Capped
            } else {
                ScrollGrowthPhase::Growing
            },
            offset: match state.edge {
                ScrollGrowthEdge::Top => ScrollOffsetAdjustment::End,
                ScrollGrowthEdge::Bottom => ScrollOffsetAdjustment::Start,
            },
        };
    }
    let next = (state.height + diff).min(cap);
    let offset = if cap - next > SCROLL_EDGE_TOLERANCE {
        match state.edge {
            ScrollGrowthEdge::Top => ScrollOffsetAdjustment::End,
            ScrollGrowthEdge::Bottom => ScrollOffsetAdjustment::Start,
        }
    } else if state.edge == ScrollGrowthEdge::Bottom && scroll < maximum {
        ScrollOffsetAdjustment::Exact(state.height + diff - cap)
    } else {
        ScrollOffsetAdjustment::Preserve
    };
    let height = px(f32::from(next).ceil());
    ScrollGrowthPlan {
        height,
        phase: if height >= cap - SCROLL_EDGE_TOLERANCE {
            ScrollGrowthPhase::Capped
        } else {
            ScrollGrowthPhase::Growing
        },
        offset,
    }
}

/// Keeps the reference text inside an aligned scrolling surface while
/// honoring viewport collisions. `desired` is the unscrolled text alignment.
pub(super) fn aligned_scroll_origin(
    desired: Point<Pixels>,
    reference: Bounds<Pixels>,
    popup: Size<Pixels>,
    viewport: Bounds<Pixels>,
    padding: Edges<Pixels>,
) -> Point<Pixels> {
    let left = viewport.left() + padding.left;
    let top = viewport.top() + padding.top;
    let right = (viewport.right() - padding.right - popup.width).max(left);
    let bottom = (viewport.bottom() - padding.bottom - popup.height).max(top);
    let reference_low = (reference.bottom() - popup.height).clamp(top, bottom);
    let reference_high = reference.top().clamp(reference_low, bottom);
    point(
        desired.x.clamp(left, right),
        desired.y.clamp(reference_low, reference_high),
    )
}

fn origin(
    anchor: Bounds<Pixels>,
    popup_size: Size<Pixels>,
    side: PopupSide,
    align: PopupAlign,
    options: PopupPositionOptions,
) -> Point<Pixels> {
    let align_offset = if align == PopupAlign::End {
        -options.align_offset
    } else {
        options.align_offset
    };
    let (leading, extent, popup_extent) = if side.is_vertical() {
        (anchor.left(), anchor.size.width, popup_size.width)
    } else {
        (anchor.top(), anchor.size.height, popup_size.height)
    };
    let cross = match align {
        PopupAlign::Start => leading,
        PopupAlign::Center => leading + (extent - popup_extent) / 2.,
        PopupAlign::End => leading + extent - popup_extent,
    } + align_offset;
    match side {
        PopupSide::Top => point(
            cross,
            anchor.top() - popup_size.height - options.side_offset,
        ),
        PopupSide::Right => point(anchor.right() + options.side_offset, cross),
        PopupSide::Bottom => point(cross, anchor.bottom() + options.side_offset),
        PopupSide::Left => point(
            anchor.left() - popup_size.width - options.side_offset,
            cross,
        ),
    }
}

fn side_overflow(
    origin: Point<Pixels>,
    popup_size: Size<Pixels>,
    boundary: Bounds<Pixels>,
    vertical: bool,
) -> Pixels {
    let (start, length, lower, upper) = if vertical {
        (
            origin.y,
            popup_size.height,
            boundary.top(),
            boundary.bottom(),
        )
    } else {
        (
            origin.x,
            popup_size.width,
            boundary.left(),
            boundary.right(),
        )
    };
    (lower - start).max(px(0.)) + (start + length - upper).max(px(0.))
}

fn shift(origin: Pixels, extent: Pixels, lower: Pixels, upper: Pixels) -> Pixels {
    origin.min(upper - extent).max(lower)
}

fn validate_bounds(bounds: Bounds<Pixels>) {
    assert!(
        f32::from(bounds.origin.x).is_finite() && f32::from(bounds.origin.y).is_finite(),
        "popup geometry origins must be finite"
    );
    validate_size(bounds.size);
}

fn validate_size(value: Size<Pixels>) {
    assert!(
        f32::from(value.width).is_finite()
            && f32::from(value.height).is_finite()
            && value.width >= px(0.)
            && value.height >= px(0.),
        "popup geometry sizes must be finite and nonnegative"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointer_corridor_preserves_all_four_troughs_and_return_after_landing() {
        let trigger = bounds(100., 100., 40., 30.);
        for (side, popup, exit, gap) in [
            (
                PopupSide::Top,
                bounds(70., 0., 100., 60.),
                point(px(120.), px(99.)),
                point(px(120.), px(80.)),
            ),
            (
                PopupSide::Bottom,
                bounds(70., 180., 100., 60.),
                point(px(120.), px(131.)),
                point(px(120.), px(150.)),
            ),
            (
                PopupSide::Left,
                bounds(-40., 70., 100., 100.),
                point(px(99.), px(120.)),
                point(px(80.), px(120.)),
            ),
            (
                PopupSide::Right,
                bounds(200., 70., 100., 100.),
                point(px(141.), px(120.)),
                point(px(170.), px(120.)),
            ),
            (
                PopupSide::Top,
                bounds(110., 40., 20., 20.),
                point(px(120.), px(99.)),
                point(px(120.), px(80.)),
            ),
            (
                PopupSide::Bottom,
                bounds(110., 180., 20., 20.),
                point(px(120.), px(131.)),
                point(px(120.), px(150.)),
            ),
            (
                PopupSide::Left,
                bounds(60., 110., 20., 10.),
                point(px(99.), px(115.)),
                point(px(90.), px(115.)),
            ),
            (
                PopupSide::Right,
                bounds(200., 110., 20., 10.),
                point(px(141.), px(115.)),
                point(px(170.), px(115.)),
            ),
        ] {
            let corridor = PointerCorridor::new(trigger, popup, side, exit);
            let (corridor, decision) = corridor.sample(gap, Duration::ZERO);
            assert_eq!(decision, CorridorDecision::Keep, "{side:?}");
            let (corridor, decision) = corridor.sample(gap, Duration::from_secs(1));
            assert_eq!(
                decision,
                CorridorDecision::Keep,
                "stationary trough {side:?}"
            );
            let (corridor, decision) = corridor.sample(popup.center(), Duration::from_secs(2));
            assert_eq!(decision, CorridorDecision::Keep);
            let (corridor, decision) = corridor.sample(gap, Duration::from_secs(3));
            assert_eq!(decision, CorridorDecision::Keep, "return {side:?}");
            assert_eq!(
                corridor
                    .sample(point(px(500.), px(500.)), Duration::from_secs(4))
                    .1,
                CorridorDecision::Close
            );
        }
    }
    #[test]
    fn pointer_corridor_uses_direction_speed_and_a_bounded_intent_deadline() {
        let trigger = bounds(100., 100., 40., 30.);
        for (side, popup, exit, toward) in [
            (
                PopupSide::Top,
                bounds(70., 0., 100., 60.),
                point(px(135.), px(99.)),
                point(px(145.), px(80.)),
            ),
            (
                PopupSide::Bottom,
                bounds(70., 180., 100., 60.),
                point(px(135.), px(131.)),
                point(px(145.), px(150.)),
            ),
            (
                PopupSide::Right,
                bounds(200., 70., 100., 100.),
                point(px(141.), px(120.)),
                point(px(170.), px(140.)),
            ),
            (
                PopupSide::Left,
                bounds(-40., 70., 100., 100.),
                point(px(99.), px(120.)),
                point(px(80.), px(140.)),
            ),
        ] {
            let (corridor, decision) =
                PointerCorridor::new(trigger, popup, side, exit).sample(toward, Duration::ZERO);
            assert_eq!(
                decision,
                CorridorDecision::KeepUntil(Duration::from_millis(40)),
                "{side:?}"
            );
            assert_eq!(
                corridor.sample(toward, Duration::from_millis(20)).1,
                CorridorDecision::Close,
                "stationary polygon {side:?}"
            );
            assert_eq!(
                PointerCorridor::new(
                    trigger,
                    popup,
                    side,
                    match side {
                        PopupSide::Top => gpui::point(trigger.center().x, trigger.bottom()),
                        PopupSide::Bottom => gpui::point(trigger.center().x, trigger.top()),
                        PopupSide::Left => gpui::point(trigger.right(), trigger.center().y),
                        PopupSide::Right => gpui::point(trigger.left(), trigger.center().y),
                    }
                )
                .sample(toward, Duration::ZERO)
                .1,
                CorridorDecision::Close,
                "opposite exit {side:?}"
            );
            assert_eq!(
                corridor
                    .landed()
                    .sample(toward, Duration::from_millis(20))
                    .1,
                CorridorDecision::Close
            );
        }
    }

    #[test]
    fn aligned_scroll_growth_accepts_signed_zero_geometry() {
        for (scroll, maximum) in [(px(-0.0), px(0.0)), (px(0.0), px(-0.0))] {
            let plan = plan_scroll_growth(
                ScrollGrowth {
                    edge: ScrollGrowthEdge::Bottom,
                    height: px(200.),
                    phase: ScrollGrowthPhase::Growing,
                },
                px(700.),
                scroll,
                maximum,
            );
            assert_eq!(plan.height, px(200.));
            assert_eq!(plan.offset, ScrollOffsetAdjustment::Start);
        }
    }
    #[test]
    #[should_panic(expected = "invalid growth geometry")]
    fn aligned_scroll_growth_rejects_negative_geometry() {
        plan_scroll_growth(
            ScrollGrowth {
                edge: ScrollGrowthEdge::Bottom,
                height: px(200.),
                phase: ScrollGrowthPhase::Growing,
            },
            px(700.),
            px(-0.5),
            px(200.),
        );
    }
    #[test]
    #[should_panic(expected = "invalid growth geometry")]
    fn aligned_scroll_growth_rejects_nan_geometry() {
        plan_scroll_growth(
            ScrollGrowth {
                edge: ScrollGrowthEdge::Bottom,
                height: px(200.),
                phase: ScrollGrowthPhase::Growing,
            },
            px(700.),
            px(f32::NAN),
            px(200.),
        );
    }

    #[test]
    fn aligned_scroll_growth_consumes_distance_then_preserves_capped_scrolling() {
        for (edge, height, cap, scroll, max, expected_height, expected_offset, phase) in [
            (
                ScrollGrowthEdge::Bottom,
                200.,
                700.,
                100.,
                200.,
                300.,
                ScrollOffsetAdjustment::Start,
                ScrollGrowthPhase::Growing,
            ),
            (
                ScrollGrowthEdge::Top,
                200.,
                380.,
                0.,
                100.,
                300.,
                ScrollOffsetAdjustment::End,
                ScrollGrowthPhase::Growing,
            ),
            (
                ScrollGrowthEdge::Top,
                300.,
                380.,
                0.,
                100.,
                380.,
                ScrollOffsetAdjustment::Preserve,
                ScrollGrowthPhase::Capped,
            ),
            (
                ScrollGrowthEdge::Bottom,
                300.,
                380.,
                100.,
                200.,
                380.,
                ScrollOffsetAdjustment::Exact(px(20.)),
                ScrollGrowthPhase::Capped,
            ),
            (
                ScrollGrowthEdge::Bottom,
                200.,
                700.,
                0.5,
                200.,
                200.5,
                ScrollOffsetAdjustment::Start,
                ScrollGrowthPhase::Growing,
            ),
            (
                ScrollGrowthEdge::Top,
                200.,
                700.,
                99.5,
                100.,
                200.5,
                ScrollOffsetAdjustment::End,
                ScrollGrowthPhase::Growing,
            ),
            (
                ScrollGrowthEdge::Bottom,
                225.538,
                225.538,
                14.,
                174.462,
                226.,
                ScrollOffsetAdjustment::Exact(px(14.)),
                ScrollGrowthPhase::Capped,
            ),
            (
                ScrollGrowthEdge::Bottom,
                200.,
                0.,
                100.,
                200.,
                0.,
                ScrollOffsetAdjustment::Preserve,
                ScrollGrowthPhase::Capped,
            ),
        ] {
            let plan = plan_scroll_growth(
                ScrollGrowth {
                    edge,
                    height: px(height),
                    phase: ScrollGrowthPhase::Growing,
                },
                px(cap),
                px(scroll),
                px(max),
            );
            assert_eq!(
                plan,
                ScrollGrowthPlan {
                    height: px(expected_height),
                    phase,
                    offset: expected_offset
                }
            );
        }
        let plan = plan_scroll_growth(
            ScrollGrowth {
                edge: ScrollGrowthEdge::Top,
                height: px(380.),
                phase: ScrollGrowthPhase::Capped,
            },
            px(380.),
            px(19.5),
            px(20.),
        );
        assert_eq!(plan.offset, ScrollOffsetAdjustment::Preserve);
        assert_eq!(plan.height, px(380.));
    }

    #[test]
    fn aligned_scrolling_origin_contains_reference_in_a_short_viewport() {
        let reference = Bounds::new(point(px(80.), px(200.)), size(px(160.), px(26.)));
        let viewport = Bounds::new(point(px(0.), px(0.)), size(px(1000.), px(800.)));
        let popup = size(px(160.), px(120.));
        let origin = aligned_scroll_origin(
            point(px(80.), px(-1000.)),
            reference,
            popup,
            viewport,
            Edges::all(px(5.)),
        );
        assert_eq!(origin, point(px(80.), px(106.)));
        assert!(origin.y <= reference.top());
        assert!(origin.y + popup.height >= reference.bottom());
    }

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    fn options(side: PopupSide, align: PopupAlign) -> PopupPositionOptions {
        PopupPositionOptions {
            min_anchor_width: None,
            side,
            align,
            side_offset: px(4.),
            align_offset: px(0.),
            collision_padding: Edges::all(px(5.)),
            side_collision: PopupAxisCollision::FlipThenShift,
            align_collision: PopupAxisCollision::FlipThenShift,
        }
    }

    #[test]
    fn physical_sides_and_alignments_use_measured_anchor() {
        let anchor = bounds(100., 100., 80., 40.);
        let boundary = bounds(0., 0., 400., 400.);
        let cases = [
            (PopupSide::Top, PopupAlign::Start, (100., 76.)),
            (PopupSide::Right, PopupAlign::Center, (184., 110.)),
            (PopupSide::Bottom, PopupAlign::End, (120., 144.)),
            (PopupSide::Left, PopupAlign::End, (36., 120.)),
        ];
        for (side, align, (x, y)) in cases {
            let actual = resolve_position(
                anchor,
                size(px(60.), px(20.)),
                boundary,
                options(side, align),
            );
            assert_eq!(actual.bounds, bounds(x, y, 60., 20.));
            assert_eq!((actual.side, actual.align), (side, align));
            assert_eq!(actual.anchor_size, anchor.size);
        }
    }

    #[test]
    fn side_flips_near_each_boundary_edge() {
        for (anchor, requested, expected) in [
            (
                bounds(100., 5., 40., 20.),
                PopupSide::Top,
                PopupSide::Bottom,
            ),
            (
                bounds(255., 100., 40., 20.),
                PopupSide::Right,
                PopupSide::Left,
            ),
            (
                bounds(100., 275., 40., 20.),
                PopupSide::Bottom,
                PopupSide::Top,
            ),
            (
                bounds(5., 100., 40., 20.),
                PopupSide::Left,
                PopupSide::Right,
            ),
        ] {
            let actual = resolve_position(
                anchor,
                size(px(80.), px(60.)),
                bounds(0., 0., 300., 300.),
                options(requested, PopupAlign::Start),
            );
            assert_eq!(actual.side, expected);
            assert!(actual.bounds.left() >= px(5.) && actual.bounds.top() >= px(5.));
            assert!(actual.bounds.right() <= px(295.) && actual.bounds.bottom() <= px(295.));
        }
    }

    #[test]
    fn alignment_flips_before_shifting_and_offsets_reverse_at_end() {
        let mut config = options(PopupSide::Bottom, PopupAlign::Start);
        config.align_offset = px(3.);
        let actual = resolve_position(
            bounds(250., 100., 40., 20.),
            size(px(100.), px(50.)),
            bounds(0., 0., 300., 300.),
            config,
        );
        assert_eq!(actual.align, PopupAlign::End);
        assert_eq!(actual.bounds.left(), px(187.));
        assert_eq!(actual.bounds.top(), px(124.));
    }

    #[test]
    fn independent_axis_policies_keep_or_shift_without_flipping() {
        let anchor = bounds(280., 270., 20., 20.);
        let mut config = options(PopupSide::Bottom, PopupAlign::Start);
        config.side_collision = PopupAxisCollision::Keep;
        config.align_collision = PopupAxisCollision::Keep;
        let kept = resolve_position(
            anchor,
            size(px(50.), px(50.)),
            bounds(0., 0., 300., 300.),
            config,
        );
        assert_eq!(kept.bounds, bounds(280., 294., 50., 50.));
        config.align_collision = PopupAxisCollision::Shift;
        let cross_shifted =
            resolve_position(anchor, kept.bounds.size, bounds(0., 0., 300., 300.), config);
        assert_eq!(cross_shifted.bounds, bounds(245., 294., 50., 50.));
        config.side_collision = PopupAxisCollision::Shift;
        let shifted =
            resolve_position(anchor, kept.bounds.size, bounds(0., 0., 300., 300.), config);
        assert_eq!(shifted.bounds, bounds(245., 245., 50., 50.));
        assert_eq!(shifted.side, PopupSide::Bottom);
    }

    #[test]
    fn both_sides_too_small_choose_less_overflow_and_ties_keep_request() {
        let actual = resolve_position(
            bounds(100., 220., 40., 20.),
            size(px(80.), px(250.)),
            bounds(0., 0., 300., 300.),
            options(PopupSide::Bottom, PopupAlign::Start),
        );
        assert_eq!(actual.side, PopupSide::Top);
        assert_eq!(actual.bounds.top(), px(5.));
        let tied = resolve_position(
            bounds(100., 140., 40., 20.),
            size(px(80.), px(250.)),
            bounds(0., 0., 300., 300.),
            options(PopupSide::Bottom, PopupAlign::Start),
        );
        assert_eq!(tied.side, PopupSide::Bottom);
    }

    #[test]
    fn asymmetric_padding_and_nonzero_boundary_origin_are_respected() {
        let mut config = options(PopupSide::Bottom, PopupAlign::Start);
        config.collision_padding = Edges {
            top: px(7.),
            right: px(11.),
            bottom: px(13.),
            left: px(17.),
        };
        let actual = resolve_position(
            bounds(290., 290., 30., 20.),
            size(px(100.), px(100.)),
            bounds(20., 30., 300., 300.),
            config,
        );
        assert_eq!(actual.side, PopupSide::Top);
        assert_eq!(actual.bounds, bounds(209., 186., 100., 100.));
        assert_eq!(actual.available_size, size(px(272.), px(249.)));
    }

    #[test]
    fn oversized_popup_keeps_dimensions_and_reports_available_room() {
        let actual = resolve_position(
            bounds(140., 140., 20., 20.),
            size(px(400.), px(500.)),
            bounds(0., 0., 300., 300.),
            options(PopupSide::Bottom, PopupAlign::Center),
        );
        assert_eq!(actual.bounds, bounds(5., 5., 400., 500.));
        assert_eq!(actual.available_size, size(px(290.), px(131.)));
    }

    #[test]
    fn latest_anchor_and_boundary_measurements_change_position_immediately() {
        let config = options(PopupSide::Bottom, PopupAlign::Start);
        let before = resolve_position(
            bounds(100., 100., 40., 20.),
            size(px(80.), px(60.)),
            bounds(0., 0., 300., 300.),
            config,
        );
        let after = resolve_position(
            bounds(120., 230., 60., 30.),
            before.bounds.size,
            bounds(0., 0., 300., 280.),
            config,
        );
        assert_eq!(before.bounds.origin, point(px(100.), px(124.)));
        assert_eq!(after.bounds.origin, point(px(120.), px(166.)));
        assert_eq!(after.anchor_size, size(px(60.), px(30.)));
        assert_eq!(after.side, PopupSide::Top);
    }

    #[test]
    fn negative_gap_allows_intentional_overlap() {
        let mut config = options(PopupSide::Bottom, PopupAlign::Start);
        config.side_offset = px(-8.);
        let actual = resolve_position(
            bounds(100., 100., 40., 20.),
            size(px(80.), px(60.)),
            bounds(0., 0., 300., 300.),
            config,
        );
        assert_eq!(actual.bounds.top(), px(112.));
    }

    #[test]
    fn zero_sized_padded_boundary_has_zero_available_size() {
        let actual = resolve_position(
            bounds(20., 20., 0., 0.),
            size(px(40.), px(40.)),
            bounds(10., 10., 0., 0.),
            options(PopupSide::Bottom, PopupAlign::Start),
        );
        assert_eq!(actual.available_size, size(px(0.), px(0.)));
        assert_eq!(actual.bounds.origin, point(px(15.), px(15.)));
    }

    #[test]
    #[should_panic(expected = "popup side offset must be finite")]
    fn invalid_geometry_is_rejected() {
        let mut config = options(PopupSide::Bottom, PopupAlign::Start);
        config.side_offset = px(f32::NAN);
        resolve_position(
            bounds(0., 0., 20., 20.),
            size(px(40.), px(40.)),
            bounds(0., 0., 300., 300.),
            config,
        );
    }
    #[test]
    fn non_sticky_popups_follow_anchor_scroll_in_all_four_side_directions() {
        let boundary = bounds(0., 0., 800., 600.);
        let popup = size(px(120.), px(80.));
        let initial = bounds(200., 200., 40., 24.);
        for (side, delta) in [
            (PopupSide::Bottom, point(px(0.), px(-500.))),
            (PopupSide::Top, point(px(0.), px(700.))),
            (PopupSide::Right, point(px(-500.), px(0.))),
            (PopupSide::Left, point(px(900.), px(0.))),
        ] {
            let mut config = options(side, PopupAlign::Start);
            config.side_collision = PopupAxisCollision::Flip;
            config.align_collision = PopupAxisCollision::Shift;
            let before = resolve_position(initial, popup, boundary, config);
            let scrolled = Bounds::new(initial.origin + delta, initial.size);
            let after = resolve_position(scrolled, popup, boundary, config);
            assert_eq!(before.side, side);
            assert_eq!(after.side, side);
            assert_eq!(
                after.bounds.origin,
                before.bounds.origin + delta,
                "side={side:?}"
            );
            match side {
                PopupSide::Bottom => {
                    assert_eq!(after.bounds.top(), scrolled.bottom() + config.side_offset)
                }
                PopupSide::Top => {
                    assert_eq!(after.bounds.bottom(), scrolled.top() - config.side_offset)
                }
                PopupSide::Right => {
                    assert_eq!(after.bounds.left(), scrolled.right() + config.side_offset)
                }
                PopupSide::Left => {
                    assert_eq!(after.bounds.right(), scrolled.left() - config.side_offset)
                }
            }
        }
    }
    #[test]
    fn non_sticky_main_axis_does_not_disable_alignment_axis_collision_shift() {
        let mut config = options(PopupSide::Bottom, PopupAlign::Start);
        config.side_collision = PopupAxisCollision::Flip;
        config.align_collision = PopupAxisCollision::Shift;
        let anchor = bounds(-40., -300., 40., 24.);
        let result = resolve_position(
            anchor,
            size(px(120.), px(80.)),
            bounds(0., 0., 800., 600.),
            config,
        );
        assert_eq!(result.side, PopupSide::Bottom);
        assert_eq!(result.bounds.top(), anchor.bottom() + config.side_offset);
        assert_eq!(result.bounds.left(), config.collision_padding.left);
    }
}
