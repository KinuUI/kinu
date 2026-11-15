use crate::Button;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, FocusHandle, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, Refineable, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px,
};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

type Slot = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The placement affects layout ownership and motion, not the notice's semantic role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerPlacement {
    Inline,
    Sticky,
}

/// Visual importance controls placement; logical tab order remains insertion order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BannerActionPriority {
    Primary,
    Secondary,
    Quiet,
}

#[derive(Clone)]
pub struct BannerAction {
    id: ElementId,
    priority: BannerActionPriority,
    render: Rc<dyn Fn(&BannerActionPresentation, &mut Window, &mut App) -> AnyElement>,
}
/// Stable native action ownership, independent of the selected responsive layout branch.
#[derive(Clone)]
pub struct BannerActionPresentation {
    pub id: ElementId,
    pub focus: FocusHandle,
}
impl BannerAction {
    pub fn new(
        id: impl Into<ElementId>,
        priority: BannerActionPriority,
        render: impl Fn(&BannerActionPresentation, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            priority,
            render: Rc::new(render),
        }
    }
}

/// Editable presentation; the primitive owns placement, focus, visibility, and input rules.
#[derive(Clone, Default)]
pub struct BannerAppearance {
    pub surface: StyleRefinement,
    pub body: StyleRefinement,
    pub title: StyleRefinement,
    pub description: StyleRefinement,
    pub icon: StyleRefinement,
    pub actions_trailing: StyleRefinement,
    pub actions_below: StyleRefinement,
    pub dismiss: StyleRefinement,
    pub dismiss_hover: StyleRefinement,
    pub dismiss_focus: StyleRefinement,
    pub dismiss_transition: Option<gpui::StyleTransition>,
}

/// Finite, interruptible row/content animation parameters, supplied by the styled source.
#[derive(Clone)]
pub struct BannerMotion {
    pub enter_row: gpui::Animation,
    pub enter_content: gpui::Animation,
    pub enter_delay: Duration,
    pub exit_row: gpui::Animation,
    pub initial_scale: f32,
    pub exit_scale: f32,
    pub reduced_enter: gpui::Animation,
    pub reduced_exit: gpui::Animation,
}
impl BannerMotion {
    pub fn instant() -> Self {
        let instant = gpui::Animation::new(Duration::ZERO);
        Self {
            enter_row: instant.clone(),
            enter_content: instant.clone(),
            enter_delay: Duration::ZERO,
            exit_row: instant.clone(),
            initial_scale: 1.,
            exit_scale: 1.,
            reduced_enter: instant.clone(),
            reduced_exit: instant,
        }
    }
    fn validate(&self) {
        for animation in [
            &self.enter_row,
            &self.enter_content,
            &self.exit_row,
            &self.reduced_enter,
            &self.reduced_exit,
        ] {
            assert!(
                animation.oneshot && !animation.synced,
                "Banner motion requires finite one-shot animations"
            );
        }
        assert!(
            self.initial_scale.is_finite() && self.initial_scale >= 0.,
            "invalid Banner initial scale: {}",
            self.initial_scale
        );
        assert!(
            self.exit_scale.is_finite() && (0. ..=1.).contains(&self.exit_scale),
            "invalid Banner exit scale: {}",
            self.exit_scale
        );
    }
}

#[derive(Clone)]
struct Tween {
    from: f32,
    to: f32,
    started: Instant,
    delay: Duration,
    animation: gpui::Animation,
}
impl Tween {
    fn value(&self, now: Instant) -> (f32, bool) {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed < self.delay {
            return (self.from, false);
        }
        let elapsed = elapsed - self.delay;
        if self.animation.duration.is_zero() || elapsed >= self.animation.duration {
            return (self.to, true);
        }
        let progress = elapsed.as_secs_f32() / self.animation.duration.as_secs_f32();
        (
            self.from + (self.to - self.from) * (self.animation.easing)(progress),
            false,
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct MotionValue {
    row: f32,
    shown: f32,
    scale: f32,
    done: bool,
}
enum Segment {
    Settled(MotionValue),
    Enter {
        row: Tween,
        shown: Tween,
        scale: Tween,
        fixed: bool,
        reduced: bool,
    },
    Exit {
        row: Tween,
        opacity: Tween,
        from: MotionValue,
        end: f32,
        fixed: bool,
        reduced: bool,
    },
}
struct BannerState {
    target_open: bool,
    reduced: bool,
    focus: FocusHandle,
    dismiss_focus: Option<FocusHandle>,
    actions: Rc<[BannerActionPresentation]>,
    segment: Segment,
}
impl BannerState {
    fn new(open: bool, focus: FocusHandle) -> Self {
        let value = if open { 1. } else { 0. };
        Self {
            target_open: open,
            reduced: false,
            focus,
            dismiss_focus: None,
            actions: Rc::from([]),
            segment: Segment::Settled(MotionValue {
                row: value,
                shown: value,
                scale: 1.,
                done: true,
            }),
        }
    }
    fn sample(&self, now: Instant) -> MotionValue {
        match &self.segment {
            Segment::Settled(value) => *value,
            Segment::Enter {
                row,
                shown,
                scale,
                fixed,
                reduced,
            } => {
                let (row, row_done) = row.value(now);
                let (shown, shown_done) = shown.value(now);
                let (scale, scale_done) = scale.value(now);
                MotionValue {
                    row: row.clamp(0., 1.),
                    shown: if *fixed && !reduced {
                        row.clamp(0., 1.)
                    } else {
                        shown.clamp(0., 1.)
                    },
                    scale: if *fixed || *reduced { 1. } else { scale },
                    done: row_done && shown_done && scale_done,
                }
            }
            Segment::Exit {
                row,
                opacity,
                from,
                end,
                fixed,
                reduced,
            } => {
                let (row, row_done) = row.value(now);
                let row = row.clamp(0., 1.);
                if *reduced {
                    let (shown, done) = opacity.value(now);
                    return MotionValue {
                        row,
                        shown,
                        scale: 1.,
                        done,
                    };
                }
                let shown = if *fixed {
                    row
                } else {
                    let progress = if from.row > *end {
                        (row - end) / (from.row - end)
                    } else if from.row > 0. {
                        row / from.row
                    } else {
                        0.
                    };
                    from.shown * progress.clamp(0., 1.)
                };
                MotionValue {
                    row,
                    shown,
                    scale: if *fixed {
                        1.
                    } else {
                        from.scale.min(row.max(*end))
                    },
                    done: row_done,
                }
            }
        }
    }
    fn update(
        &mut self,
        open: bool,
        fixed: bool,
        reduced: bool,
        motion: &BannerMotion,
        now: Instant,
    ) {
        if self.target_open == open && self.reduced == reduced {
            return;
        }
        let from = self.sample(now);
        if self.target_open == open && from.done {
            self.reduced = reduced;
            return;
        }
        self.target_open = open;
        self.reduced = reduced;
        let tween = |from, to, delay, animation| Tween {
            from,
            to,
            started: now,
            delay,
            animation,
        };
        let instant = gpui::Animation::new(Duration::ZERO);
        self.segment = if open {
            let content = if reduced {
                motion.reduced_enter.clone()
            } else {
                motion.enter_content.clone()
            };
            let delay = if reduced || fixed {
                Duration::ZERO
            } else {
                motion.enter_delay
            };
            Segment::Enter {
                row: tween(
                    from.row,
                    1.,
                    Duration::ZERO,
                    if reduced {
                        instant.clone()
                    } else {
                        motion.enter_row.clone()
                    },
                ),
                shown: tween(from.shown, 1., delay, content.clone()),
                scale: tween(
                    if from.row == 0. {
                        motion.initial_scale
                    } else {
                        from.scale
                    },
                    1.,
                    delay,
                    content,
                ),
                fixed,
                reduced,
            }
        } else {
            Segment::Exit {
                row: tween(
                    from.row,
                    0.,
                    Duration::ZERO,
                    if reduced {
                        instant
                    } else {
                        motion.exit_row.clone()
                    },
                ),
                opacity: tween(from.shown, 0., Duration::ZERO, motion.reduced_exit.clone()),
                from,
                end: motion.exit_scale.min(0.99),
                fixed,
                reduced,
            }
        };
    }
}

/// A controlled notice with explicit content slots and native dismissal/focus ownership.
#[derive(IntoElement)]
pub struct Banner {
    id: ElementId,
    open: bool,
    placement: BannerPlacement,
    role: Role,
    title: Option<Slot>,
    description: Option<Slot>,
    title_text: Option<SharedString>,
    description_text: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    accessibility_description: Option<SharedString>,
    icon: Option<Slot>,
    dismiss_icon: Option<Slot>,
    dismiss_label: SharedString,
    actions: Vec<BannerAction>,
    on_open_change: Option<OpenChange>,
    appearance: BannerAppearance,
    motion: BannerMotion,
    actions_breakpoint: Pixels,
    surrounding_gap: Pixels,
    style: StyleRefinement,
}
impl Banner {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            id: id.into(),
            open,
            placement: BannerPlacement::Inline,
            role: Role::Status,
            title: None,
            description: None,
            title_text: None,
            description_text: None,
            accessibility_label: None,
            accessibility_description: None,
            icon: None,
            dismiss_icon: None,
            dismiss_label: "Dismiss".into(),
            actions: Vec::new(),
            on_open_change: None,
            appearance: BannerAppearance::default(),
            motion: BannerMotion::instant(),
            actions_breakpoint: px(0.),
            surrounding_gap: px(0.),
            style: StyleRefinement::default(),
        }
    }
    pub fn title(mut self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.title_text = Some(text.clone());
        self.title = Some(Rc::new(move |_, _| {
            div().child(text.clone()).into_any_element()
        }));
        self
    }
    pub fn title_slot(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.title_text = None;
        self.title = Some(Rc::new(render));
        self
    }
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.description_text = Some(text.clone());
        self.description = Some(Rc::new(move |_, _| {
            div().child(text.clone()).into_any_element()
        }));
        self
    }
    pub fn description_slot(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.description_text = None;
        self.description = Some(Rc::new(render));
        self
    }
    /// Supplies an explicit name for custom content without discovering descendants.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
    /// Supplies an explicit description for a custom description slot.
    pub fn accessibility_description(mut self, description: impl Into<SharedString>) -> Self {
        self.accessibility_description = Some(description.into());
        self
    }
    pub fn icon(mut self, render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.icon = Some(Rc::new(render));
        self
    }
    pub fn dismiss_icon(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.dismiss_icon = Some(Rc::new(render));
        self
    }
    pub fn dismiss_label(mut self, text: impl Into<SharedString>) -> Self {
        self.dismiss_label = text.into();
        self
    }
    pub fn action(mut self, action: BannerAction) -> Self {
        self.actions.push(action);
        self
    }
    pub fn placement(mut self, placement: BannerPlacement) -> Self {
        self.placement = placement;
        self
    }
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
    pub fn appearance(mut self, appearance: BannerAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    pub fn motion(mut self, motion: BannerMotion) -> Self {
        motion.validate();
        self.motion = motion;
        self
    }
    pub fn actions_breakpoint(mut self, breakpoint: Pixels) -> Self {
        assert!(
            f32::from(breakpoint).is_finite() && breakpoint >= px(0.),
            "invalid Banner breakpoint: {breakpoint:?}"
        );
        self.actions_breakpoint = breakpoint;
        self
    }
    /// Pass the same gap value used by the surrounding column to reclaim its space on dismissal.
    pub fn surrounding_gap(mut self, gap: Pixels) -> Self {
        assert!(
            f32::from(gap).is_finite() && gap >= px(0.),
            "invalid Banner surrounding gap: {gap:?}"
        );
        self.surrounding_gap = gap;
        self
    }
    pub fn on_open_change(
        mut self,
        callback: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(callback));
        self
    }

    fn surface(
        &self,
        below: bool,
        action_facts: &[BannerActionPresentation],
        dismiss_focus: Option<&FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let mut body = div().flex().flex_col().flex_1().min_w(px(0.));
        body.style().refine(&self.appearance.body);
        if let Some(title) = &self.title {
            let mut child = div().child(title(window, cx));
            child.style().refine(&self.appearance.title);
            body = body.child(child);
        }
        if let Some(description) = &self.description {
            let mut child = div().child(description(window, cx));
            child.style().refine(&self.appearance.description);
            body = body.child(child);
        }
        let mut actions = div().flex().items_center().flex_wrap();
        if below {
            actions.style().refine(&self.appearance.actions_below);
        } else {
            actions.style().refine(&self.appearance.actions_trailing);
        }
        // Sort only visual placement. Prepaint retains the caller's logical tab/AX order.
        let mut visual_order: Vec<usize> = (0..self.actions.len()).collect();
        visual_order.sort_by(|left, right| {
            let left = self.actions[*left].priority;
            let right = self.actions[*right].priority;
            if below {
                left.cmp(&right)
            } else {
                right.cmp(&left)
            }
        });
        for index in &visual_order {
            actions = actions.child((self.actions[*index].render)(
                &action_facts[*index],
                window,
                cx,
            ));
        }
        let logical_order: Rc<[usize]> = (0..self.actions.len())
            .map(|index| {
                visual_order
                    .iter()
                    .position(|visual| *visual == index)
                    .expect("every Banner action has a visual position")
            })
            .collect();
        let prepaint_order = logical_order.clone();
        actions = actions
            .with_dynamic_prepaint_order(move |_, _| prepaint_order.iter().copied().collect())
            .with_dynamic_paint_order(move |_, _| logical_order.iter().copied().collect());
        let mut actions = Some(actions);
        if below && !self.actions.is_empty() {
            body = body.child(
                actions
                    .take()
                    .expect("Banner actions have one layout owner"),
            );
        }
        let mut surface = div().flex().w_full().min_w(px(0.));
        surface = if self.description.is_some() || below && !self.actions.is_empty() {
            surface.items_start()
        } else {
            surface.items_center()
        };
        surface.style().refine(&self.appearance.surface);
        if let Some(icon) = &self.icon {
            let mut child = div().flex_none().child(icon(window, cx));
            child.style().refine(&self.appearance.icon);
            surface = surface.child(child);
        }
        surface = surface.child(body);
        if !below && !self.actions.is_empty() {
            surface = surface.child(
                actions
                    .take()
                    .expect("Banner actions have one layout owner"),
            );
        }
        if let Some(icon) = &self.dismiss_icon {
            let change = self.on_open_change.clone();
            let mut dismiss = Button::new("dismiss")
                .track_focus(
                    dismiss_focus.expect("mounted Banner dismiss button has a native focus owner"),
                )
                .accessibility_label(self.dismiss_label.clone())
                .child(icon(window, cx))
                .on_click(move |_, window, cx| {
                    if let Some(change) = &change {
                        change(false, window, cx);
                    }
                });
            dismiss.style().refine(&self.appearance.dismiss);
            dismiss = dismiss
                .hover(|_| self.appearance.dismiss_hover.clone())
                .focus_visible(|_| self.appearance.dismiss_focus.clone());
            if let Some(transition) = &self.appearance.dismiss_transition {
                dismiss = dismiss.transition(transition.clone());
            }
            surface = surface.child(dismiss);
        }
        surface.into_any_element()
    }
}
impl Styled for Banner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn focus_neighbour(parent: &FocusHandle, window: &mut Window, cx: &mut App) {
    if !parent.contains_focused(window, cx) {
        return;
    }
    let Some(first) = window.first_tabbable_within(parent) else {
        window.blur(cx);
        return;
    };
    let mut last = first.clone();
    while let Some(next) = window.next_tabbable(&last) {
        if next == first || !parent.contains(&next, window) {
            break;
        }
        last = next;
    }
    if let Some(after) = window.next_tabbable(&last)
        && !parent.contains(&after, window)
        && window.first_in_focus_order(&[last.clone(), after.clone()]) == Some(last)
    {
        after.focus(window, cx);
        return;
    }
    if let Some(before) = window.previous_tabbable(&first)
        && !parent.contains(&before, window)
        && window.first_in_focus_order(&[before.clone(), first]) == Some(before.clone())
    {
        before.focus(window, cx);
        return;
    }
    window.blur(cx);
}

impl RenderOnce for Banner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let runtime = window.use_keyed_state((self.id.clone(), "banner-owner"), cx, |_, cx| {
            BannerState::new(self.open, cx.focus_handle().tab_stop(false))
        });
        let now = cx.background_executor().now();
        let fixed = self.placement == BannerPlacement::Sticky;
        let (value, focus, action_facts, dismiss_focus) = runtime.update(cx, |state, cx| {
            if state.actions.len() != self.actions.len()
                || state
                    .actions
                    .iter()
                    .zip(&self.actions)
                    .any(|(old, new)| old.id != new.id)
            {
                state.actions = self
                    .actions
                    .iter()
                    .enumerate()
                    .map(|(index, action)| {
                        assert!(
                            !self.actions[..index]
                                .iter()
                                .any(|previous| previous.id == action.id),
                            "Banner action IDs must be unique: {:?}",
                            action.id
                        );
                        BannerActionPresentation {
                            id: action.id.clone(),
                            focus: state
                                .actions
                                .iter()
                                .find(|old| old.id == action.id)
                                .map(|old| old.focus.clone())
                                .unwrap_or_else(|| cx.focus_handle()),
                        }
                    })
                    .collect();
            }
            if self.dismiss_icon.is_some() && state.dismiss_focus.is_none() {
                state.dismiss_focus = Some(cx.focus_handle());
            }
            if state.target_open && !self.open {
                focus_neighbour(&state.focus, window, cx);
            }
            state.update(self.open, fixed, cx.reduce_motion(), &self.motion, now);
            (
                state.sample(now),
                state.focus.clone(),
                state.actions.clone(),
                state.dismiss_focus.clone(),
            )
        });
        if !self.open && value.done {
            return div().into_any_element();
        }
        if !value.done {
            window.request_animation_frame();
        }
        let content = if self.description.is_some() || self.actions.is_empty() {
            self.surface(true, &action_facts, dismiss_focus.as_ref(), window, cx)
        } else {
            let narrow = self.surface(true, &action_facts, dismiss_focus.as_ref(), window, cx);
            let wide = self.surface(false, &action_facts, dismiss_focus.as_ref(), window, cx);
            gpui::intrinsic_container_query(self.actions_breakpoint, narrow, wide)
                .into_any_element()
        };
        let content = div()
            .min_w(px(0.))
            .min_h(px(0.))
            .opacity(value.shown)
            .pointer_events(value.shown > 0.5)
            .child(BannerTransform {
                child: content,
                scale: value.scale,
                slide: if fixed && !cx.reduce_motion() {
                    value.row - 1.
                } else {
                    0.
                },
            });
        let mut root = div()
            .id(self.id.clone())
            .track_focus(&focus)
            .role(self.role)
            .grid()
            .grid_rows_fraction(1, value.row)
            .w_full()
            .mb(self.surrounding_gap * (value.row - 1.))
            .child(content);
        if fixed || !self.open {
            root = root.overflow_hidden();
        }
        if fixed {
            root = root.sticky().top(px(0.));
        }
        if let Some(label) = self.accessibility_label.or(self.title_text) {
            root = root.aria_label(label);
        }
        if let Some(description) = self.accessibility_description.or(self.description_text) {
            root = root.aria_description(description);
        }
        root.style().refine(&self.style);
        let live = match self.role {
            Role::Alert => gpui::accesskit::Live::Assertive,
            Role::Status => gpui::accesskit::Live::Polite,
            _ => gpui::accesskit::Live::Off,
        };
        let root = crate::live_region::LiveRegion(root, live).into_any_element();
        if self.open {
            root
        } else {
            crate::popup::InertContent { child: root }.into_any_element()
        }
    }
}

struct BannerTransform {
    child: AnyElement,
    scale: f32,
    slide: f32,
}
impl IntoElement for BannerTransform {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for BannerTransform {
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
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let origin = gpui::point(bounds.center().x, bounds.top());
        window.with_element_translation(
            gpui::point(px(0.), bounds.size.height * self.slide),
            |window| {
                window.with_element_scale(origin, self.scale, |window| {
                    self.child.prepaint(window, cx)
                })
            },
        );
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let origin = gpui::point(bounds.center().x, bounds.top());
        window.with_element_translation(
            gpui::point(px(0.), bounds.size.height * self.slide),
            |window| {
                window.with_element_scale(origin, self.scale, |window| self.child.paint(window, cx))
            },
        );
    }
}

#[cfg(test)]
mod tests;
