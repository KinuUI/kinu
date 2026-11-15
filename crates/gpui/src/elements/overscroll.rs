//! Elastic displacement for the shared scrolling machinery. Viewport geometry stays fixed.
use crate::{
    App, Bounds, Hitbox, Pixels, Point, ScrollEvent, ScrollHandle, TouchPhase, Window,
    px,
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
/// The axes enabled by a scroll viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollAxes {
    /// No scroll axis.
    None,
    /// Only vertical scrolling.
    Vertical,
    /// Only horizontal scrolling.
    Horizontal,
    /// Independent horizontal and vertical scrolling.
    Both,
}
impl ScrollAxes {
    /// Whether the axis is enabled.
    pub fn contains(self, axis: crate::Axis) -> bool {
        matches!(
            (self, axis),
            (Self::Both, _)
                | (Self::Vertical, crate::Axis::Vertical)
                | (Self::Horizontal, crate::Axis::Horizontal)
        )
    }
}
#[derive(Clone, Copy)]
enum ScrollAxis {
    Horizontal,
    Vertical,
}

impl ScrollAxis {
    fn component(self, point: crate::Point<Pixels>) -> Pixels {
        match self {
            Self::Horizontal => point.x,
            Self::Vertical => point.y,
        }
    }

    fn extent(self, bounds: Bounds<Pixels>) -> f32 {
        f32::from(match self {
            Self::Horizontal => bounds.size.width,
            Self::Vertical => bounds.size.height,
        })
        .max(1.0)
    }

    fn accepts(self, delta: crate::Point<Pixels>) -> bool {
        let primary = self.component(delta);
        let secondary = match self {
            Self::Horizontal => delta.y,
            Self::Vertical => delta.x,
        };
        primary != Pixels::ZERO && primary.abs() >= secondary.abs()
    }
}

const TOUCH_TIMEOUT: Duration = Duration::from_millis(350);
const MOMENTUM_GAP: Duration = Duration::from_millis(120);
const RETURN_FREQUENCY: f32 = 16.0;

#[derive(Debug)]
struct ReturnMotion {
    start: Instant,
    position: f32,
    velocity: f32,
}

impl ReturnMotion {
    fn sample(&self, now: Instant) -> f32 {
        let seconds = now.saturating_duration_since(self.start).as_secs_f32();
        let slope = self.velocity + RETURN_FREQUENCY * self.position;
        (self.position + slope * seconds) * (-RETURN_FREQUENCY * seconds).exp()
    }
}

#[derive(Default, Debug)]
struct Stretch {
    travel: f32,
    last_touch: Option<Instant>,
    moved: bool,
    momentum_event: Option<Instant>,
    bounced: bool,
    returning: Option<ReturnMotion>,
    frame_pending: bool,
}

impl Stretch {
    fn displacement(&self, extent: f32) -> f32 {
        let resisted = self.travel * 0.5;
        resisted / (1.0 + resisted.abs() / extent)
    }

    fn begin(&mut self, now: Instant, extent: f32) {
        let visible = self.offset(now, extent);
        self.travel = 2.0 * visible / (1.0 - visible.abs() / extent);
        self.returning = None;
        self.last_touch = Some(now);
        self.moved = false;
        self.momentum_event = None;
        self.bounced = false;
    }

    fn end(&mut self, now: Instant, extent: f32, allow_momentum: bool) {
        let position = self.displacement(extent);
        self.last_touch = None;
        self.travel = 0.0;
        self.momentum_event = allow_momentum.then_some(now);
        self.bounced = position != 0.0;
        if self.bounced {
            self.returning = Some(ReturnMotion {
                start: now,
                position,
                velocity: 0.0,
            });
        }
    }

    fn drag(&mut self, delta: f32, remaining: f32, now: Instant, extent: f32) -> bool {
        self.last_touch = Some(now);
        self.moved = true;
        if self.travel == 0.0 {
            self.travel = (delta.abs() - remaining.max(0.0))
                .max(0.0)
                .min(extent)
                .copysign(delta);
            return false;
        }
        let inward = self.travel.signum() != delta.signum();
        let next = self.travel + delta;
        if inward && next * self.travel <= 0.0 {
            self.travel = 0.0;
            return false;
        }
        self.travel = next.clamp(-extent, extent);
        inward
    }

    fn fling(&mut self, delta: f32, remaining: f32, now: Instant, extent: f32) -> bool {
        let Some(previous) = self.momentum_event.take() else {
            return false;
        };
        let gap = now.saturating_duration_since(previous);
        if gap > MOMENTUM_GAP {
            return false;
        }
        self.momentum_event = Some(now);
        if self.bounced || delta.abs() <= remaining.max(0.0) {
            return false;
        }
        let seconds = gap.as_secs_f32().clamp(1.0 / 240.0, 1.0 / 30.0);
        let peak = (extent * 0.12).min(80.0);
        let limit = peak * RETURN_FREQUENCY * std::f32::consts::E;
        self.returning = Some(ReturnMotion {
            start: now,
            position: 0.0,
            velocity: (delta / seconds).clamp(-limit, limit),
        });
        self.bounced = true;
        true
    }

    fn expire_touch(&mut self, now: Instant, extent: f32) {
        if self
            .last_touch
            .is_some_and(|last| now.saturating_duration_since(last) >= TOUCH_TIMEOUT)
        {
            self.end(now, extent, false);
        }
    }

    fn offset(&mut self, now: Instant, extent: f32) -> f32 {
        self.expire_touch(now, extent);
        if let Some(motion) = &self.returning {
            let offset = motion.sample(now);
            // An impact starts at zero displacement, so allow it to build before testing for rest.
            if now.saturating_duration_since(motion.start) < MOMENTUM_GAP || offset.abs() >= 0.25 {
                return offset;
            }
            self.returning = None;
        }
        self.displacement(extent)
    }
}

/// Persistent elastic state owned by the native scroll handle, not a visual wrapper.
#[derive(Clone, Default, Debug)]
pub(crate) struct ElasticScroll(Rc<RefCell<ElasticState>>);

#[derive(Default, Debug)]
struct ElasticState {
    axes: [Stretch; 2],
    offset: Point<Pixels>,
}

impl ElasticScroll {
    pub(crate) fn offset(&self) -> Point<Pixels> {
        self.0.borrow().offset
    }

    pub(crate) fn prepaint(
        &self,
        handle: &ScrollHandle,
        bounds: Bounds<Pixels>,
        axes: ScrollAxes,
        window: &mut Window,
        cx: &App,
    ) -> Point<Pixels> {
        let mut state = self.0.borrow_mut();
        let now = Instant::now();
        for (index, axis, enabled) in scroll_axes(axes) {
            let stretch = &mut state.axes[index];
            if !enabled
                || cx.reduce_motion()
                || cx.has_active_drag()
                || !window.accepts_scroll_gesture(handle)
            {
                *stretch = Stretch::default();
            }
            let offset = px(stretch.offset(now, axis.extent(bounds)));
            if offset != Pixels::ZERO || stretch.returning.is_some() {
                if !std::mem::replace(&mut stretch.frame_pending, true) {
                    schedule_frame(self, index, window.current_view(), window);
                }
            }
            match axis {
                ScrollAxis::Horizontal => state.offset.x = offset,
                ScrollAxis::Vertical => state.offset.y = offset,
            }
        }
        state.offset
    }

    pub(crate) fn scroll_event(
        &self,
        handle: &ScrollHandle,
        hitbox: &Hitbox,
        axes: ScrollAxes,
        event: &ScrollEvent,
        delta: Point<Pixels>,
        owner: crate::EntityId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let elastic = self;
        if cx.reduce_motion()
            || cx.has_active_drag()
            || event.modifiers.control
            || event.modifiers.platform
            || !window.accepts_scroll_gesture(&handle)
        {
            return;
        }
        if !event.is_continuous() {
            return;
        }
        let hovered = hitbox.id.should_handle_scroll(window);
        let bounds = handle.bounds();
        let offset = handle.offset();
        let max = handle.max_offset();
        for (index, axis, enabled) in scroll_axes(axes) {
            if !enabled {
                continue;
            }
            let mut state = elastic.0.borrow_mut();
            let stretch = &mut state.axes[index];
            let now = Instant::now();
            let extent = axis.extent(bounds);
            let primary = f32::from(axis.component(delta));
            let logical = f32::from(axis.component(offset));
            let remaining = if primary > 0. {
                -logical
            } else {
                f32::from(axis.component(max)) + logical
            };
            let aligned = axis.accepts(delta);
            if event.touch_phase == TouchPhase::Started {
                if hovered {
                    stretch.begin(now, extent);
                    if aligned && stretch.drag(primary, remaining, now, extent) {
                        cx.stop_propagation();
                    }
                }
            } else {
                stretch.expire_touch(now, extent);
                let touching = stretch.last_touch.is_some();
                if touching
                    && hovered
                    && aligned
                    && matches!(event.touch_phase, TouchPhase::Moved | TouchPhase::Ended)
                    && stretch.drag(primary, remaining, now, extent)
                {
                    cx.stop_propagation();
                }
                if touching && event.touch_phase == TouchPhase::Ended {
                    stretch.end(now, extent, hovered && (stretch.moved || aligned));
                } else if touching
                    && (event.touch_phase == TouchPhase::Cancelled
                        || (!stretch.moved && delta.x == Pixels::ZERO && delta.y == Pixels::ZERO))
                {
                    stretch.end(now, extent, false);
                } else if !touching && hovered && aligned && event.touch_phase == TouchPhase::Moved
                {
                    stretch.fling(primary, remaining, now, extent);
                }
            }
            let active = (stretch.travel != 0. || stretch.returning.is_some())
                && !std::mem::replace(&mut stretch.frame_pending, true);
            drop(state);
            if active {
                schedule_frame(&elastic, index, owner, window);
            }
        }
    }
}

fn scroll_axes(axes: ScrollAxes) -> [(usize, ScrollAxis, bool); 2] {
    [
        (
            0,
            ScrollAxis::Horizontal,
            axes.contains(crate::Axis::Horizontal),
        ),
        (
            1,
            ScrollAxis::Vertical,
            axes.contains(crate::Axis::Vertical),
        ),
    ]
}

fn schedule_frame(elastic: &ElasticScroll, index: usize, owner: crate::EntityId, window: &Window) {
    // The callback releases the frame guard before invalidating the owning view.
    let elastic = elastic.clone();
    window.on_next_frame(move |_, cx| {
        elastic.0.borrow_mut().axes[index].frame_pending = false;
        cx.notify(owner);
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScrollDelta;
    use std::time::Duration;

    use crate::{
        Context, InteractiveElement, IntoElement, Modifiers, ParentElement, Render, ScrollSource,
        StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, div, point,
    };

    struct NativeViewport {
        scroll: Option<ScrollHandle>,
        clicks: usize,
        axes: ScrollAxes,
    }
    impl Render for NativeViewport {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let content = div().w(px(600.)).h(px(500.)).child(
                div()
                    .id("target")
                    .debug_selector(|| "target".into())
                    .w(px(30.))
                    .h(px(30.))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.clicks += 1;
                        cx.notify();
                    })),
            );
            let mut viewport = div()
                .id("native")
                .debug_selector(|| "native".into())
                .w(px(160.))
                .h(px(120.))
                .border_2()
                .rounded(px(12.))
                .overflow_scroll()
                .child(content);
            if self.axes != ScrollAxes::Both {
                viewport = viewport.scroll_elasticity(self.axes);
            }
            if let Some(handle) = &self.scroll {
                viewport = viewport.track_scroll(handle);
            }
            viewport
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    fn gesture(cx: &mut VisualTestContext, delta: Point<Pixels>, phase: TouchPhase) {
        cx.simulate_event(ScrollEvent {
            position: point(px(80.), px(60.)),
            delta: ScrollDelta::Pixels(delta),
            modifiers: Modifiers::default(),
            touch_phase: phase,
            source: ScrollSource::Pointer,
        });
        draw(cx);
    }
    #[crate::test]
    fn native_scroll_moves_only_contents_and_hitboxes_on_both_axes(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let (view, cx) = cx.add_window_view(|_, _| NativeViewport {
            scroll: Some(handle.clone()),
            clicks: 0,
            axes: ScrollAxes::Both,
        });
        draw(cx);
        let viewport = cx.debug_bounds("native").unwrap();
        let target = cx.debug_bounds("target").unwrap();
        for delta in [point(px(60.), px(0.)), point(px(0.), px(60.))] {
            gesture(cx, delta, TouchPhase::Started);
            let displaced = cx.debug_bounds("target").unwrap();
            assert_eq!(cx.debug_bounds("native").unwrap(), viewport);
            assert_eq!(handle.bounds(), viewport);
            assert_eq!(handle.offset(), Point::default());
            assert_ne!(displaced.origin, target.origin);
            let measured = displaced.origin - target.origin;
            let elastic = handle.overscroll_offset();
            assert!((measured.x - elastic.x).abs() <= px(0.5));
            assert!((measured.y - elastic.y).abs() <= px(0.5));
            let before = view.read_with(cx, |v, _| v.clicks);
            cx.simulate_click(target.center(), Modifiers::default());
            assert_eq!(
                view.read_with(cx, |v, _| v.clicks),
                before,
                "The old hitbox must not remain in the exposed viewport background"
            );
            cx.simulate_click(displaced.center(), Modifiers::default());
            assert_eq!(view.read_with(cx, |v, _| v.clicks), before + 1);
            // Disable feedback between axes to reset the spring deterministically.
            view.update(cx, |v, cx| {
                v.axes = ScrollAxes::None;
                cx.notify();
            });
            draw(cx);
            assert_eq!(handle.overscroll_offset(), Point::default());
            view.update(cx, |v, cx| {
                v.axes = ScrollAxes::Both;
                cx.notify();
            });
            draw(cx);
        }
    }
    #[crate::test]
    fn native_scroll_without_an_external_handle_bounces_by_default(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| NativeViewport {
            scroll: None,
            clicks: 0,
            axes: ScrollAxes::Both,
        });
        draw(cx);
        let viewport = cx.debug_bounds("native").unwrap();
        let target = cx.debug_bounds("target").unwrap();
        gesture(cx, point(px(0.), px(40.)), TouchPhase::Started);
        assert_eq!(cx.debug_bounds("native").unwrap(), viewport);
        assert!(cx.debug_bounds("target").unwrap().top() > target.top());
    }

    #[crate::test]
    fn native_nested_fling_keeps_parent_stationary(cx: &mut TestAppContext) {
        struct NestedAxes {
            outer: ScrollHandle,
            inner: ScrollHandle,
        }
        impl Render for NestedAxes {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .id("outer")
                    .w(px(240.))
                    .h(px(180.))
                    .overflow_y_scroll()
                    .track_scroll(&self.outer)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("inner")
                                    .w(px(200.))
                                    .h(px(100.))
                                    .flex_none()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.inner)
                                    .child(div().w(px(200.)).h(px(600.))),
                            )
                            .child(div().h(px(500.)).flex_none()),
                    )
            }
        }
        let outer = ScrollHandle::new();
        let inner = ScrollHandle::new();
        let (_, cx) = cx.add_window_view(|_, _| NestedAxes {
            outer: outer.clone(),
            inner: inner.clone(),
        });
        draw(cx);
        for (phase, delta) in [
            (TouchPhase::Started, 0.),
            (TouchPhase::Moved, -80.),
            (TouchPhase::Ended, 0.),
            (TouchPhase::Moved, -450.),
            (TouchPhase::Moved, -40.),
        ] { gesture(cx, point(px(0.), px(delta)), phase); }
        assert_eq!(inner.offset().y, -inner.max_offset().y);
        assert_eq!(outer.offset().y, px(0.), "An inner fling must not move its native parent");
        assert_eq!(outer.overscroll_offset().y, px(0.));
    }

    #[crate::test]
    fn horizontal_scroll_does_not_move_the_vertical_parent(cx: &mut TestAppContext) {
        struct NestedAxes {
            outer: ScrollHandle,
            inner: ScrollHandle,
        }
        impl Render for NestedAxes {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .id("outer")
                    .w(px(240.))
                    .h(px(180.))
                    .overflow_y_scroll()
                    .track_scroll(&self.outer)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("inner")
                                    .w(px(200.))
                                    .h(px(100.))
                                    .flex_none()
                                    .overflow_x_scroll()
                                    .track_scroll(&self.inner)
                                    .child(div().w(px(600.)).h(px(100.))),
                            )
                            .child(div().h(px(500.)).flex_none()),
                    )
            }
        }
        let outer = ScrollHandle::new();
        let inner = ScrollHandle::new();
        let (_, cx) = cx.add_window_view(|_, _| NestedAxes {
            outer: outer.clone(),
            inner: inner.clone(),
        });
        draw(cx);
        for (phase, delta) in [
            (TouchPhase::Started, 0.),
            (TouchPhase::Moved, -40.),
            (TouchPhase::Ended, 0.),
            (TouchPhase::Moved, -20.),
        ] {
            gesture(cx, point(px(delta), px(0.)), phase);
            assert_eq!(
                outer.offset().y,
                px(0.),
                "Horizontal input must not be converted into vertical parent scrolling"
            );
        }
        assert_eq!(inner.offset().x, px(-60.));
        // A small vertical component must not leak out of a horizontal gesture.
        for (phase, x, y) in [
            (TouchPhase::Started, 0., 0.),
            (TouchPhase::Moved, -40., -2.),
            (TouchPhase::Ended, 0., 0.),
            (TouchPhase::Moved, -20., -1.),
        ] {
            gesture(cx, point(px(x), px(y)), phase);
            assert_eq!(outer.offset().y, px(0.));
        }
        assert_eq!(inner.offset().x, px(-120.));
        // Noise on the secondary axis must not create an elastic parent bounce either.
        for (phase, x, y) in [
            (TouchPhase::Started, 40., 0.),
            (TouchPhase::Moved, 10., 1.),
            (TouchPhase::Moved, 0., 2.),
        ] {
            gesture(cx, point(px(x), px(y)), phase);
            assert_eq!(outer.offset().y, px(0.));
            assert_eq!(
                outer.overscroll_offset().y,
                px(0.),
                "A horizontal gesture must not create an elastic vertical parent bounce"
            );
        }
        // A new vertical gesture passes through the horizontal-only viewport.
        gesture(cx, point(px(0.), px(-30.)), TouchPhase::Started);
        assert_eq!(outer.offset().y, px(-30.));
        assert_eq!(inner.offset().x, px(-70.));
    }

    #[test]
    fn touching_during_return_keeps_the_visible_position() {
        let now = Instant::now();
        let mut stretch = Stretch::default();
        stretch.begin(now, 500.0);
        stretch.drag(100.0, 0.0, now, 500.0);
        stretch.end(now, 500.0, true);
        let caught = now + Duration::from_millis(60);
        let before = stretch.offset(caught, 500.0);
        assert!(before > 0.0);
        stretch.begin(caught, 500.0);
        assert!((stretch.offset(caught, 500.0) - before).abs() < 0.001);
        assert!(stretch.drag(-1.0, 0.0, caught, 500.0));
        assert!(stretch.offset(caught, 500.0) < before);
    }

    #[test]
    fn momentum_at_the_edge_starts_one_continuous_bounce() {
        let now = Instant::now();
        let mut stretch = Stretch::default();
        stretch.begin(now, 500.0);
        stretch.drag(-10.0, 100.0, now, 500.0);
        stretch.end(now, 500.0, true);
        let impact = now + Duration::from_millis(16);
        assert!(stretch.fling(-12.0, 3.0, impact, 500.0));
        assert_eq!(stretch.offset(impact, 500.0), 0.0);
        let next = impact + Duration::from_millis(16);
        assert!(stretch.offset(next, 500.0) < 0.0);
        assert!(!stretch.fling(-10.0, 0.0, next, 500.0));
    }

    #[test]
    fn standalone_wheel_and_momentum_after_a_pull_do_not_start_a_bounce() {
        let now = Instant::now();
        let mut stretch = Stretch::default();
        assert!(!stretch.fling(12.0, 0.0, now, 500.0));
        stretch.begin(now, 500.0);
        stretch.drag(50.0, 0.0, now, 500.0);
        stretch.end(now, 500.0, true);
        assert!(!stretch.fling(12.0, 0.0, now + Duration::from_millis(16), 500.0));
    }
}
