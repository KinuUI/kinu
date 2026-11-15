use scheduler::Instant;
use std::{cell::Cell, rc::Rc, time::Duration};

use crate::{
    AnyElement, App, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    ParentElement, SpringAnimation, SpringConfig, SpringPlayback, SpringState, SpringTarget,
    Window,
};

pub use easing::*;
use smallvec::SmallVec;

/// One independently selectable computed-style transition channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StyleTransitionProperty {
    /// A solid background color.
    Background,
    /// The inherited text color.
    TextColor,
    /// The border color.
    BorderColor,
    /// The four corner radii, resolved in logical pixels.
    CornerRadii,
    /// Compatible shadow lists.
    BoxShadow,
    /// Element opacity.
    Opacity,
    /// Visual translation, without changing layout.
    Translation,
    /// Compatible definite width and height values.
    Size,
    /// The focus outline color.
    OutlineColor,
    /// The focus outline width.
    OutlineWidth,
    /// Explicit font weight.
    FontWeight,
    /// Matching variable-font axes.
    FontVariations,
}

/// The explicitly selected transition channels retained when motion is reduced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StyleTransitionReducedMotion {
    /// Apply every property immediately, preserving the default behavior.
    #[default]
    Snap,
    /// Animate opacity only when it belongs to the selected property set.
    OpacityOnly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TransitionProperties(u16);
impl TransitionProperties {
    fn from_properties(properties: impl IntoIterator<Item = StyleTransitionProperty>) -> Self {
        Self(
            properties
                .into_iter()
                .fold(0, |set, property| set | (1 << property as u8)),
        )
    }
    fn contains(self, property: StyleTransitionProperty) -> bool {
        self.0 & (1 << property as u8) != 0
    }
    fn opacity_only(self) -> Self {
        Self(self.0 & (1 << StyleTransitionProperty::Opacity as u8))
    }
}

/// A timed transition between explicitly selected computed visual styles.
#[derive(Clone)]
pub struct StyleTransition {
    animation: Animation,
    properties: TransitionProperties,
    reduced_motion: StyleTransitionReducedMotion,
}
impl StyleTransition {
    pub(crate) fn animates_text_color(&self) -> bool {
        self.properties.contains(StyleTransitionProperty::TextColor)
    }
    /// Replaces the property set. Unselected properties apply immediately.
    pub fn properties(
        mut self,
        properties: impl IntoIterator<Item = StyleTransitionProperty>,
    ) -> Self {
        self.properties = TransitionProperties::from_properties(properties);
        self
    }
    /// Selects the transition policy used by App's reduced-motion preference.
    pub fn reduced_motion(mut self, policy: StyleTransitionReducedMotion) -> Self {
        self.reduced_motion = policy;
        self
    }
    pub(crate) fn for_motion_preference(&self, reduced: bool) -> Self {
        let mut effective = self.clone();
        if reduced {
            effective.properties = match self.reduced_motion {
                StyleTransitionReducedMotion::Snap => TransitionProperties::default(),
                StyleTransitionReducedMotion::OpacityOnly => self.properties.opacity_only(),
            };
        }
        effective
    }
    /// Transitions font attributes, colors, opacity, shadows, size, outlines and translation.
    pub fn new(animation: Animation) -> Self {
        use StyleTransitionProperty::*;
        assert!(
            animation.oneshot && !animation.synced,
            "Style transitions require a one-shot animation"
        );
        Self {
            animation,
            properties: TransitionProperties::from_properties([
                Background,
                TextColor,
                BorderColor,
                BoxShadow,
                Opacity,
                Translation,
                Size,
                OutlineColor,
                OutlineWidth,
                FontWeight,
                FontVariations,
            ]),
            reduced_motion: StyleTransitionReducedMotion::Snap,
        }
    }
    /// Transitions opacity while applying all other properties immediately.
    pub fn opacity(animation: Animation) -> Self {
        Self::new(animation).properties([StyleTransitionProperty::Opacity])
    }
    /// Transitions visual translation without interpolating other style properties.
    pub fn transform(animation: Animation) -> Self {
        Self::new(animation).properties([StyleTransitionProperty::Translation])
    }
    /// Transitions explicit font weight, matching variable-font axes, and text color.
    pub fn typography(animation: Animation) -> Self {
        use StyleTransitionProperty::*;
        Self::new(animation).properties([FontWeight, FontVariations, TextColor])
    }
    /// Transitions solid background, border, and inherited text colors only.
    pub fn colors(animation: Animation) -> Self {
        use StyleTransitionProperty::*;
        Self::new(animation).properties([Background, BorderColor, TextColor])
    }
    /// Transitions inherited text and border colors without animating the background.
    pub fn text_border_colors(animation: Animation) -> Self {
        use StyleTransitionProperty::*;
        Self::new(animation).properties([TextColor, BorderColor])
    }
    /// Transitions inherited text color and box shadows without animating other properties.
    pub fn text_shadow(animation: Animation) -> Self {
        use StyleTransitionProperty::*;
        Self::new(animation).properties([TextColor, BoxShadow])
    }
    /// Transitions inherited text color, box shadows, and solid background only.
    pub fn text_shadow_background(animation: Animation) -> Self {
        use StyleTransitionProperty::*;
        Self::new(animation).properties([TextColor, BoxShadow, Background])
    }
    /// Transitions text color and focus-ring outline color/width only.
    pub fn ring(animation: Animation) -> Self {
        use StyleTransitionProperty::*;
        Self::new(animation).properties([TextColor, OutlineColor, OutlineWidth])
    }
    /// Transitions text, focus ring, and background color without moving geometry.
    pub fn ring_background(animation: Animation) -> Self {
        use StyleTransitionProperty::*;
        Self::new(animation).properties([TextColor, OutlineColor, OutlineWidth, Background])
    }
}

pub(crate) struct StyleTransitionState {
    from: crate::Style,
    target: crate::Style,
    started: Instant,
    previous: Option<StyleTransition>,
}

impl StyleTransitionState {
    pub(crate) fn new(style: &crate::Style, now: Instant) -> Self {
        Self {
            from: style.clone(),
            target: style.clone(),
            started: now,
            previous: None,
        }
    }

    fn sample(
        &self,
        transition: &StyleTransition,
        now: Instant,
        rem: crate::Pixels,
    ) -> crate::Style {
        let elapsed = (now - self.started).as_secs_f32();
        let duration = transition.animation.duration.as_secs_f32();
        let progress = if duration == 0. {
            1.
        } else {
            (elapsed / duration).min(1.)
        };
        let delta = (transition.animation.easing)(progress);
        let mut result = self.target.clone();
        let contains = |property| transition.properties.contains(property);
        use StyleTransitionProperty::*;
        if contains(FontWeight) {
            if let (Some(from), Some(target)) =
                (self.from.text.font_weight, self.target.text.font_weight)
            {
                result.text.font_weight =
                    Some(crate::FontWeight(from.0 + (target.0 - from.0) * delta));
            }
        }
        if contains(FontVariations) {
            if let (Some(from), Some(target)) = (
                &self.from.text.font_variations,
                &self.target.text.font_variations,
            ) {
                let from_values: Vec<_> = from.iter().collect();
                let target_values: Vec<_> = target.iter().collect();
                if from_values.len() == target_values.len()
                    && from_values
                        .iter()
                        .zip(&target_values)
                        .all(|(left, right)| left.0 == right.0)
                {
                    result.text.font_variations = Some(
                        crate::FontVariations::new(from_values.into_iter().zip(target_values).map(
                            |((axis, value), (_, target))| (axis, value + (target - value) * delta),
                        ))
                        .expect(
                            "Finite font transition endpoints and progress produce finite axes",
                        ),
                    );
                }
            }
        }
        if contains(Translation) {
            result.translation = crate::point(
                self.from
                    .translation
                    .x
                    .interpolate(self.target.translation.x, delta, rem),
                self.from
                    .translation
                    .y
                    .interpolate(self.target.translation.y, delta, rem),
            );
        }
        if contains(Background) {
            let solid = |fill: &Option<crate::Fill>| {
                fill.as_ref()
                    .and_then(crate::Fill::color)
                    .and_then(|color| color.as_solid())
            };
            if solid(&self.from.background).is_some() || solid(&self.target.background).is_some() {
                result.background = transition_color(
                    solid(&self.from.background),
                    solid(&self.target.background),
                    delta,
                )
                .map(Into::into);
            }
        }
        if contains(BorderColor) {
            result.border_color =
                transition_color(self.from.border_color, self.target.border_color, delta);
        }
        if contains(TextColor) {
            result.text.color =
                transition_color(self.from.text.color, self.target.text.color, delta);
        }
        if contains(OutlineColor) {
            result.outline_color =
                transition_color(self.from.outline_color, self.target.outline_color, delta);
        }
        let length = |from: crate::AbsoluteLength,
                      target: crate::AbsoluteLength|
         -> crate::AbsoluteLength {
            crate::px(
                from.to_pixels(rem).0 + (target.to_pixels(rem).0 - from.to_pixels(rem).0) * delta,
            )
            .into()
        };
        if contains(OutlineWidth) {
            result.outline_width = length(self.from.outline_width, self.target.outline_width);
        }
        if contains(CornerRadii) {
            result.corner_radii = crate::Corners {
                top_left: length(
                    self.from.corner_radii.top_left,
                    self.target.corner_radii.top_left,
                ),
                top_right: length(
                    self.from.corner_radii.top_right,
                    self.target.corner_radii.top_right,
                ),
                bottom_right: length(
                    self.from.corner_radii.bottom_right,
                    self.target.corner_radii.bottom_right,
                ),
                bottom_left: length(
                    self.from.corner_radii.bottom_left,
                    self.target.corner_radii.bottom_left,
                ),
            };
        }
        if contains(BoxShadow) {
            result.box_shadow =
                transition_shadows(&self.from.box_shadow, &self.target.box_shadow, delta);
        }
        if contains(Size) {
            result.size = crate::size(
                transition_length(self.from.size.width, self.target.size.width, delta, rem),
                transition_length(self.from.size.height, self.target.size.height, delta, rem),
            );
        }
        if contains(Opacity) {
            result.opacity = Some(
                self.from.opacity.unwrap_or(1.)
                    + (self.target.opacity.unwrap_or(1.) - self.from.opacity.unwrap_or(1.)) * delta,
            );
        }
        result
    }

    pub(crate) fn update(
        &mut self,
        target: crate::Style,
        transition: &StyleTransition,
        now: Instant,
        rem: crate::Pixels,
    ) -> (crate::Style, bool) {
        let properties_changed = self
            .previous
            .as_ref()
            .is_some_and(|previous| previous.properties != transition.properties);
        let changed = changed_or_unsettled(&self.target, &target, transition);
        if changed || properties_changed {
            self.from = self.sample(self.previous.as_ref().unwrap_or(transition), now, rem);
            self.started = now;
        }
        self.previous = Some(transition.clone());
        self.target = target;
        let running = (now - self.started) < transition.animation.duration
            && changed_or_unsettled(&self.from, &self.target, transition);
        (self.sample(transition, now, rem), running)
    }
}

fn changed_or_unsettled(
    from: &crate::Style,
    target: &crate::Style,
    transition: &StyleTransition,
) -> bool {
    use StyleTransitionProperty::*;
    let has = |property| transition.properties.contains(property);
    (has(FontWeight) && from.text.font_weight != target.text.font_weight)
        || (has(FontVariations) && from.text.font_variations != target.text.font_variations)
        || (has(Translation) && from.translation != target.translation)
        || (has(Background) && from.background != target.background)
        || (has(BorderColor) && from.border_color != target.border_color)
        || (has(TextColor) && from.text.color != target.text.color)
        || (has(OutlineColor) && from.outline_color != target.outline_color)
        || (has(OutlineWidth) && from.outline_width != target.outline_width)
        || (has(CornerRadii) && from.corner_radii != target.corner_radii)
        || (has(Size) && from.size != target.size)
        || (has(BoxShadow) && from.box_shadow != target.box_shadow)
        || (has(Opacity) && from.opacity != target.opacity)
}

/// Missing shadows interpolate from transparent zero geometry; inset changes are discrete.
fn transition_shadows(
    from: &[crate::BoxShadow],
    to: &[crate::BoxShadow],
    delta: f32,
) -> Vec<crate::BoxShadow> {
    if delta >= 1. || from.iter().zip(to).any(|(a, b)| a.inset != b.inset) {
        return to.to_vec();
    }
    if delta <= 0. {
        return from.to_vec();
    }
    (0..from.len().max(to.len()))
        .map(|index| {
            let template = from
                .get(index)
                .or_else(|| to.get(index))
                .expect("Shadow index belongs to a nonempty list");
            let mut empty =
                crate::BoxShadow::new(crate::px(0.), crate::px(0.), template.color.opacity(0.));
            empty.inset = template.inset;
            let a = from.get(index).unwrap_or(&empty);
            let b = to.get(index).unwrap_or(&empty);
            let length = |a: crate::Pixels, b: crate::Pixels| a + (b - a) * delta;
            crate::BoxShadow {
                color: transition_color(Some(a.color), Some(b.color), delta)
                    .expect("Both shadow colors are present"),
                offset: crate::point(
                    length(a.offset.x, b.offset.x),
                    length(a.offset.y, b.offset.y),
                ),
                blur_radius: length(a.blur_radius, b.blur_radius),
                spread_radius: length(a.spread_radius, b.spread_radius),
                inset: a.inset,
            }
        })
        .collect()
}

fn transition_length(
    from: crate::Length,
    to: crate::Length,
    delta: f32,
    rem: crate::Pixels,
) -> crate::Length {
    use crate::{DefiniteLength, Length};
    if delta <= 0. {
        return from;
    }
    if delta >= 1. {
        return to;
    }
    match (from, to) {
        (
            Length::Definite(DefiniteLength::Fraction(a)),
            Length::Definite(DefiniteLength::Fraction(b)),
        ) => crate::relative(a + (b - a) * delta).into(),
        (
            Length::Definite(DefiniteLength::Absolute(a)),
            Length::Definite(DefiniteLength::Absolute(b)),
        ) => {
            crate::px(a.to_pixels(rem).0 + (b.to_pixels(rem).0 - a.to_pixels(rem).0) * delta).into()
        }
        // Auto sizes and incompatible coordinate spaces change discretely.
        _ => to,
    }
}

fn transition_color(
    from: Option<crate::Hsla>,
    to: Option<crate::Hsla>,
    delta: f32,
) -> Option<crate::Hsla> {
    if delta <= 0. {
        return from;
    }
    if delta >= 1. {
        return to;
    }
    let (from, to) = match (from, to) {
        (None, None) => return None,
        (Some(from), None) => (from, from.opacity(0.)),
        (None, Some(to)) => (to.opacity(0.), to),
        (Some(from), Some(to)) => (from, to),
    };
    let [from_l, from_c, from_h, from_alpha] =
        crate::Oklcha::from(crate::Rgba::from(from)).components();
    let [to_l, to_c, to_h, to_alpha] = crate::Oklcha::from(crate::Rgba::from(to)).components();
    let delta = f64::from(delta);
    let alpha = from_alpha + (to_alpha - from_alpha) * delta;
    let channel = |x: f64, y: f64| {
        if alpha == 0. {
            0.
        } else {
            (x * from_alpha * (1. - delta) + y * to_alpha * delta) / alpha
        }
    };
    let l = channel(from_l, to_l);
    let a = channel(
        from_c * from_h.to_radians().cos(),
        to_c * to_h.to_radians().cos(),
    );
    let b = channel(
        from_c * from_h.to_radians().sin(),
        to_c * to_h.to_radians().sin(),
    );
    Some(crate::Oklcha::new(l, a.hypot(b), b.atan2(a).to_degrees(), alpha).into())
}

/// An animation that can be applied to an element.
#[derive(Clone)]
pub struct Animation {
    /// The amount of time for which this animation should run
    pub duration: Duration,
    /// Whether to repeat this animation when it finishes
    pub oneshot: bool,
    /// Whether to derive the phase from a shared clock. See [`Animation::repeat_synced`].
    pub synced: bool,
    /// A function that maps normalized time to an animated value.
    /// The result may exceed 0..1 for easing functions that overshoot.
    pub easing: Rc<dyn Fn(f32) -> f32>,
    /// The maximum number of times per second this animation re-renders.
    /// When `None`, the animation re-renders on every frame.
    pub max_fps: Option<f32>,
}

impl Animation {
    /// Create a new animation with the given duration.
    /// By default the animation will only run once and will use a linear easing function.
    pub fn new(duration: Duration) -> Self {
        Self {
            duration,
            oneshot: true,
            synced: false,
            easing: Rc::new(linear),
            max_fps: None,
        }
    }

    /// Set the animation to loop when it finishes.
    pub fn repeat(mut self) -> Self {
        self.oneshot = false;
        self
    }

    /// Set the animation to loop when it finishes, phase-locked to a clock shared by the whole [`App`].
    pub fn repeat_synced(mut self) -> Self {
        self.oneshot = false;
        self.synced = true;
        self
    }

    /// Sets the easing function used to map normalized time to an animated value.
    ///
    /// The output is not clamped, allowing physical easing functions such as
    /// springs to overshoot.
    pub fn with_easing(mut self, easing: impl Fn(f32) -> f32 + 'static) -> Self {
        self.easing = Rc::new(easing);
        self
    }

    /// Limit how often this animation re-renders. Instead of re-rendering on
    /// every frame, the animation schedules its next render `1 / max_fps`
    /// seconds after the current one. Values that are not finite and positive
    /// are ignored.
    pub fn with_max_fps(mut self, max_fps: f32) -> Self {
        self.max_fps = Some(max_fps);
        self
    }
}

/// An extension trait for adding the animation wrapper to both Elements and Components
///
/// Animations rendered through this trait automatically respect
/// [`App::reduce_motion`](crate::App::reduce_motion): when it is set,
/// the element is rendered in a static state (the end state for oneshot
/// animations, the start state for repeating ones) and no animation frames are
/// scheduled.
pub trait AnimationExt {
    /// Render this component or element with an animation
    fn with_animation(
        self,
        id: impl Into<ElementId>,
        animation: Animation,
        animator: impl Fn(Self, f32) -> Self + 'static,
    ) -> AnimationElement<Self>
    where
        Self: Sized,
    {
        AnimationElement {
            id: id.into(),
            element: Some(self),
            animator: Box::new(move |this, _, value| animator(this, value)),
            animations: smallvec::smallvec![animation],
        }
    }

    /// Render this component or element with a chain of animations
    fn with_animations(
        self,
        id: impl Into<ElementId>,
        animations: Vec<Animation>,
        animator: impl Fn(Self, usize, f32) -> Self + 'static,
    ) -> AnimationElement<Self>
    where
        Self: Sized,
    {
        AnimationElement {
            id: id.into(),
            element: Some(self),
            animator: Box::new(animator),
            animations: animations.into(),
        }
    }

    /// Renders this component or element at the value produced by a spring.
    ///
    /// The element ID preserves position and velocity across target changes.
    /// A newly mounted spring starts at its target unless configured with
    /// [`SpringAnimation::from`].
    fn with_spring<T>(
        self,
        id: impl Into<ElementId>,
        animation: SpringAnimation<T>,
        animator: impl FnOnce(Self, T::Output) -> Self + 'static,
    ) -> SpringAnimationElement<Self>
    where
        Self: Sized,
        T: SpringTarget,
        T::Output: 'static,
    {
        let SpringAnimation {
            config,
            target,
            epsilon,
            initial,
            playback,
        } = animation;
        let scalar_target = target.target();
        SpringAnimationElement {
            id: id.into(),
            element: Some(self),
            config,
            target: scalar_target,
            epsilon,
            initial,
            playback,
            animator: Some(Box::new(move |this, value| {
                animator(this, target.resolve(value))
            })),
        }
    }
}

impl<E: IntoElement + 'static> AnimationExt for E {}

/// A GPUI element that applies an animation to another element
pub struct AnimationElement<E> {
    id: ElementId,
    element: Option<E>,
    animations: SmallVec<[Animation; 1]>,
    animator: Box<dyn Fn(E, usize, f32) -> E + 'static>,
}

/// A GPUI element driven by a stateful spring.
pub struct SpringAnimationElement<E> {
    id: ElementId,
    element: Option<E>,
    config: SpringConfig,
    target: f32,
    epsilon: f32,
    initial: Option<f32>,
    playback: SpringPlayback,
    animator: Option<Box<dyn FnOnce(E, f32) -> E + 'static>>,
}

impl<E: ParentElement> ParentElement for SpringAnimationElement<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        let Some(element) = &mut self.element else {
            return;
        };

        element.extend(elements);
    }
}

impl<E> SpringAnimationElement<E> {
    /// Returns a new [`SpringAnimationElement<E>`] after applying the given function
    /// to the element being animated.
    pub fn map_element(mut self, f: impl FnOnce(E) -> E) -> SpringAnimationElement<E> {
        self.element = self.element.map(f);
        self
    }
}

impl<E: IntoElement + 'static> IntoElement for SpringAnimationElement<E> {
    type Element = SpringAnimationElement<E>;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl<E: ParentElement> ParentElement for AnimationElement<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        let Some(element) = &mut self.element else {
            return;
        };

        element.extend(elements);
    }
}

impl<E> AnimationElement<E> {
    /// Returns a new [`AnimationElement<E>`] after applying the given function
    /// to the element being animated.
    pub fn map_element(mut self, f: impl FnOnce(E) -> E) -> AnimationElement<E> {
        self.element = self.element.map(f);
        self
    }
}

impl<E: IntoElement + 'static> IntoElement for AnimationElement<E> {
    type Element = AnimationElement<E>;

    fn into_element(self) -> Self::Element {
        self
    }
}

struct AnimationState {
    start: Instant,
    animation_ix: usize,
    /// Whether a throttled re-render (see [`Animation::with_max_fps`]) is
    /// already scheduled, so overlapping renders don't stack extra timers.
    delayed_frame_pending: Rc<Cell<bool>>,
}

struct SpringElementState {
    spring: SpringState,
    target: f32,
    config: SpringConfig,
    initial: f32,
    playback: SpringPlayback,
    updated_at: Instant,
}

impl<E: IntoElement + 'static> Element for SpringAnimationElement<E> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (crate::LayoutId, Self::RequestLayoutState) {
        window.with_element_state(global_id.unwrap(), |state, window| {
            let now = cx.background_executor().now();
            let initial = self.initial.unwrap_or(self.target);
            let mut state = state.unwrap_or_else(|| SpringElementState {
                spring: SpringState {
                    position: initial,
                    velocity: 0.0,
                },
                target: self.target,
                config: self.config,
                initial,
                playback: self.playback,
                updated_at: now,
            });

            let elapsed = now.duration_since(state.updated_at).as_secs_f32();
            match state.playback {
                SpringPlayback::Running => {
                    state.spring = state.config.step(state.spring, state.target, elapsed);
                }
                SpringPlayback::Paused
                | SpringPlayback::Stopped
                | SpringPlayback::Completed
                | SpringPlayback::Cancelled => {}
            }

            state.config = self.config;
            state.target = self.target;

            let done = match self.playback {
                SpringPlayback::Running => {
                    if cx.reduce_motion() {
                        state.spring = SpringState {
                            position: state.target,
                            velocity: 0.0,
                        };
                        true
                    } else {
                        let done =
                            state
                                .config
                                .is_settled(state.spring, state.target, self.epsilon);
                        if done {
                            state.spring = SpringState {
                                position: state.target,
                                velocity: 0.0,
                            };
                        }
                        done
                    }
                }
                SpringPlayback::Paused => true,
                SpringPlayback::Stopped => {
                    state.spring.velocity = 0.0;
                    true
                }
                SpringPlayback::Completed => {
                    state.spring = SpringState {
                        position: state.target,
                        velocity: 0.0,
                    };
                    true
                }
                SpringPlayback::Cancelled => {
                    state.spring = SpringState {
                        position: state.initial,
                        velocity: 0.0,
                    };
                    true
                }
            };
            state.playback = self.playback;
            state.updated_at = now;

            let element = self.element.take().expect("should only be called once");
            let animator = self.animator.take().expect("should only be called once");
            let mut element = animator(element, state.spring.position).into_any_element();

            if !done {
                window.request_animation_frame();
            }

            ((element.request_layout(window, cx), element), state)
        })
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: crate::Bounds<crate::Pixels>,
        element: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: crate::Bounds<crate::Pixels>,
        element: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

impl<E: IntoElement + 'static> Element for AnimationElement<E> {
    type RequestLayoutState = (AnyElement, Option<(Option<f32>, Rc<Cell<bool>>)>);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (crate::LayoutId, Self::RequestLayoutState) {
        window.with_element_state(global_id.unwrap(), |state, window| {
            let mut state = state.unwrap_or_else(|| AnimationState {
                start: Instant::now(),
                animation_ix: 0,
                delayed_frame_pending: Rc::new(Cell::new(false)),
            });
            let (animation_ix, delta, done) = if cx.reduce_motion() {
                let animation_ix = self.animations.len() - 1;
                let delta = if self.animations[animation_ix].oneshot {
                    1.0
                } else {
                    0.0
                };
                (animation_ix, delta, true)
            } else {
                let animation_ix = state.animation_ix;
                let duration = self.animations[animation_ix].duration;

                let elapsed = if self.animations[animation_ix].synced && !duration.is_zero() {
                    let elapsed = cx.background_executor().now() - cx.synced_animation_epoch;
                    // Reduce modulo the duration before f32 conversion, which loses sub-second precision at scale.
                    Duration::from_nanos((elapsed.as_nanos() % duration.as_nanos()) as u64)
                } else {
                    state.start.elapsed()
                };
                let mut delta = elapsed.as_secs_f32() / duration.as_secs_f32();

                let mut done = false;
                if delta > 1.0 {
                    if self.animations[animation_ix].oneshot {
                        if animation_ix >= self.animations.len() - 1 {
                            done = true;
                        } else {
                            state.start = Instant::now();
                            state.animation_ix += 1;
                        }
                        delta = 1.0;
                    } else {
                        delta %= 1.0;
                    }
                }
                (animation_ix, delta, done)
            };
            let delta = (self.animations[animation_ix].easing)(delta);

            debug_assert!(delta.is_finite(), "animated value should be finite");

            let element = self.element.take().expect("should only be called once");
            let mut element = (self.animator)(element, animation_ix, delta).into_any_element();

            let frame = (!done).then(|| {
                (
                    self.animations[animation_ix].max_fps,
                    state.delayed_frame_pending.clone(),
                )
            });
            (
                (element.request_layout(window, cx), (element, frame)),
                state,
            )
        })
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: crate::Bounds<crate::Pixels>,
        (element, frame): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        element.prepaint(window, cx);
        // Layout runs for clipped descendants too; only visible animation needs another frame.
        if bounds.intersects(&window.content_mask().bounds)
            && let Some((max_fps, delayed_frame_pending)) = frame
        {
            match max_fps {
                Some(max_fps) if max_fps.is_finite() && *max_fps > 0.0 => {
                    if !delayed_frame_pending.replace(true) {
                        let delayed_frame_pending = delayed_frame_pending.clone();
                        let view = window.current_view();
                        let interval = Duration::from_secs_f32(1.0 / *max_fps);
                        window
                            .spawn(cx, async move |cx| {
                                cx.background_executor().timer(interval).await;
                                delayed_frame_pending.set(false);
                                cx.update(move |_, cx| cx.notify(view)).ok();
                            })
                            .detach();
                    }
                }
                _ => window.request_animation_frame(),
            }
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: crate::Bounds<crate::Pixels>,
        (element, _): &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

mod easing {
    use std::f32::consts::PI;

    /// Creates a CSS cubic-bezier timing function with control points in the unit square.
    pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 {
        assert!([x1, y1, x2, y2].iter().all(|v| v.is_finite()));
        assert!((0. ..=1.).contains(&x1) && (0. ..=1.).contains(&x2));
        move |progress| {
            let coordinate = |t: f32, a: f32, b: f32| {
                3. * (1. - t).powi(2) * t * a + 3. * (1. - t) * t * t * b + t.powi(3)
            };
            if progress <= 0. {
                return 0.;
            }
            if progress >= 1. {
                return 1.;
            }
            let (mut low, mut high) = (0., 1.);
            for _ in 0..24 {
                let t = (low + high) * 0.5;
                if coordinate(t, x1, x2) < progress {
                    low = t;
                } else {
                    high = t;
                }
            }
            coordinate((low + high) * 0.5, y1, y2)
        }
    }

    /// The linear easing function, or delta itself
    pub fn linear(delta: f32) -> f32 {
        delta
    }

    /// The quadratic easing function, delta * delta
    pub fn quadratic(delta: f32) -> f32 {
        delta * delta
    }

    /// The quadratic ease-in-out function, which starts and ends slowly but speeds up in the middle
    pub fn ease_in_out(delta: f32) -> f32 {
        if delta < 0.5 {
            2.0 * delta * delta
        } else {
            let x = -2.0 * delta + 2.0;
            1.0 - x * x / 2.0
        }
    }

    /// The Quint ease-out function, which starts quickly and decelerates to a stop
    pub fn ease_out_quint() -> impl Fn(f32) -> f32 {
        move |delta| 1.0 - (1.0 - delta).powi(5)
    }

    /// Apply the given easing function, first in the forward direction and then in the reverse direction
    pub fn bounce(easing: impl Fn(f32) -> f32) -> impl Fn(f32) -> f32 {
        move |delta| {
            if delta < 0.5 {
                easing(delta * 2.0)
            } else {
                easing((1.0 - delta) * 2.0)
            }
        }
    }

    /// A custom easing function for pulsating alpha that slows down as it approaches 0.1
    pub fn pulsating_between(min: f32, max: f32) -> impl Fn(f32) -> f32 {
        let range = max - min;

        move |delta| {
            // Use a combination of sine and cubic functions for a more natural breathing rhythm
            let t = (delta * 2.0 * PI).sin();
            let breath = (t * t * t + t) / 2.0;

            // Map the breath to our desired alpha range
            let normalized_alpha = (breath + 1.0) / 2.0;

            min + (normalized_alpha * range)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc, time::Duration};

    use crate::{
        Animation, Context, InteractiveElement, Pixels, Render, SpringAnimation, SpringConfig,
        TestAppContext, WindowHandle, div, prelude::*, px, size,
    };

    use super::*;

    #[gpui::test]
    fn typography_transition_interpolates_axes_and_retargets_from_current_values(
        cx: &mut TestAppContext,
    ) {
        let now = cx.executor().now();
        let axes = |weight, optical_size| {
            crate::FontVariations::new([
                (crate::FontAxis::WEIGHT, weight),
                (crate::FontAxis::OPTICAL_SIZE, optical_size),
            ])
            .unwrap()
        };
        let mut initial = crate::Style::default();
        initial.text.font_weight = Some(crate::FontWeight(400.));
        initial.text.font_variations = Some(axes(400., 14.));
        let mut target = initial.clone();
        target.text.font_weight = Some(crate::FontWeight(550.));
        target.text.font_variations = Some(axes(550., 18.));
        let transition = StyleTransition::typography(Animation::new(Duration::from_millis(100)));
        let mut state = StyleTransitionState::new(&initial, now);
        state.update(target.clone(), &transition, now, px(16.));
        let halfway = now + Duration::from_millis(50);
        let (sample, running) = state.update(target, &transition, halfway, px(16.));
        assert!(running);
        assert_eq!(sample.text.font_weight, Some(crate::FontWeight(475.)));
        assert_eq!(sample.text.font_variations, Some(axes(475., 16.)));
        let mut reversed = initial.clone();
        reversed.background = Some(crate::red().into());
        let (same_frame, running) = state.update(reversed.clone(), &transition, halfway, px(16.));
        assert!(running);
        assert_eq!(same_frame.text.font_variations, sample.text.font_variations);
        assert_eq!(
            same_frame.background, reversed.background,
            "Typography must not animate the background"
        );
        let (settled, running) = state.update(
            reversed,
            &transition,
            halfway + Duration::from_millis(100),
            px(16.),
        );
        assert!(!running);
        assert_eq!(settled.text.font_variations, initial.text.font_variations);
    }

    #[gpui::test]
    fn typography_transition_applies_incompatible_axis_sets_immediately(cx: &mut TestAppContext) {
        let now = cx.executor().now();
        let mut initial = crate::Style::default();
        initial.text.font_variations =
            Some(crate::FontVariations::new([(crate::FontAxis::WEIGHT, 400.)]).unwrap());
        let mut target = initial.clone();
        target.text.font_variations =
            Some(crate::FontVariations::new([(crate::FontAxis::OPTICAL_SIZE, 18.)]).unwrap());
        let transition = StyleTransition::typography(Animation::new(Duration::from_millis(100)));
        let mut state = StyleTransitionState::new(&initial, now);
        let (sample, _) = state.update(target.clone(), &transition, now, px(16.));
        assert_eq!(sample.text.font_variations, target.text.font_variations);
    }

    #[test]
    fn shadow_list_transition_pads_missing_entries_and_changes_inset_discretely() {
        let first = crate::BoxShadow::new(px(0.), px(1.), crate::black()).blur_radius(px(3.));
        let second = crate::BoxShadow::new(px(0.), px(1.), crate::black()).blur_radius(px(2.));
        let ring = crate::BoxShadow::new(px(0.), px(0.), crate::blue()).spread_radius(px(3.));
        let shadows =
            transition_shadows(&[first.clone(), second], std::slice::from_ref(&ring), 0.5);
        assert_eq!(shadows.len(), 2);
        assert_eq!(shadows[0].spread_radius, px(1.5));
        assert_eq!(shadows[1].color.a, 0.5);
        assert_eq!(shadows[1].blur_radius, px(1.));
        let inset = ring.inset();
        assert_eq!(
            transition_shadows(&[first], std::slice::from_ref(&inset), 0.5),
            vec![inset]
        );
    }

    #[gpui::test]
    fn text_shadow_background_interpolates_only_its_declared_properties(cx: &mut TestAppContext) {
        let now = cx.executor().now();
        let transition =
            StyleTransition::text_shadow_background(Animation::new(Duration::from_millis(100)));
        let mut initial = crate::Style::default();
        initial.background = Some(crate::black().into());
        initial.text.color = Some(crate::black());
        let mut target = initial.clone();
        target.background = Some(crate::white().into());
        target.text.color = Some(crate::white());
        target.box_shadow =
            vec![crate::BoxShadow::new(px(0.), px(0.), crate::blue()).spread_radius(px(4.))];
        target.border_color = Some(crate::red());
        target.outline_color = Some(crate::blue());
        target.outline_width = px(3.).into();
        target.size = size(px(80.).into(), px(40.).into());
        target.translation = crate::point(px(7.).into(), px(9.).into());
        target.opacity = Some(0.25);
        let mut state = StyleTransitionState::new(&initial, now);
        state.update(target.clone(), &transition, now, px(16.));
        let (middle, running) = state.update(
            target.clone(),
            &transition,
            now + Duration::from_millis(50),
            px(16.),
        );
        assert!(running);
        assert_eq!(
            middle.text.color,
            transition_color(initial.text.color, target.text.color, 0.5)
        );
        assert_ne!(middle.background, initial.background);
        assert_ne!(middle.background, target.background);
        assert_eq!(middle.box_shadow[0].spread_radius, px(2.));
        assert_eq!(middle.box_shadow[0].color.a, 0.5);
        assert_eq!(middle.border_color, target.border_color);
        assert_eq!(middle.outline_color, target.outline_color);
        assert_eq!(middle.outline_width, target.outline_width);
        assert_eq!(middle.size, target.size);
        assert_eq!(middle.translation, target.translation);
        assert_eq!(middle.opacity, target.opacity);
        let shadow_only = StyleTransition::text_shadow(Animation::new(Duration::from_millis(100)));
        let mut state = StyleTransitionState::new(&initial, now);
        state.update(target.clone(), &shadow_only, now, px(16.));
        let (middle, _) = state.update(
            target.clone(),
            &shadow_only,
            now + Duration::from_millis(50),
            px(16.),
        );
        assert_eq!(middle.background, target.background);
        assert_eq!(middle.outline_width, target.outline_width);
    }

    #[gpui::test]
    fn opacity_transition_does_not_animate_unrelated_visual_properties(cx: &mut TestAppContext) {
        let now = cx.executor().now();
        let transition = StyleTransition::opacity(Animation::new(Duration::from_millis(100)));
        let initial = crate::Style::default();
        let mut target = initial.clone();
        target.opacity = Some(0.);
        target.text.color = Some(crate::blue());
        target.outline_width = px(3.).into();
        let mut state = StyleTransitionState::new(&initial, now);
        state.update(target.clone(), &transition, now, px(16.));
        let (middle, running) = state.update(
            target.clone(),
            &transition,
            now + Duration::from_millis(50),
            px(16.),
        );
        assert!(running);
        assert_eq!(middle.opacity, Some(0.5));
        assert_eq!(middle.text.color, target.text.color);
        assert_eq!(middle.outline_width, target.outline_width);
    }

    #[gpui::test]
    fn visual_transition_interpolates_shadow_lists_and_preserves_retargeting(
        cx: &mut TestAppContext,
    ) {
        let now = cx.executor().now();
        let transition = StyleTransition::new(Animation::new(Duration::from_millis(100)));
        let initial = crate::Style::default();
        let mut target = initial.clone();
        target.box_shadow = vec![
            crate::BoxShadow::new(px(4.), px(2.), crate::blue())
                .spread_radius(px(6.))
                .blur_radius(px(8.)),
        ];
        let mut state = StyleTransitionState::new(&initial, now);
        state.update(target.clone(), &transition, now, px(16.));
        let midway = now + Duration::from_millis(50);
        let (middle, running) = state.update(target.clone(), &transition, midway, px(16.));
        assert!(running);
        assert_eq!(middle.box_shadow[0].spread_radius, px(3.));
        assert_eq!(middle.box_shadow[0].blur_radius, px(4.));
        assert_eq!(middle.box_shadow[0].offset, crate::point(px(2.), px(1.)));
        assert_eq!(middle.box_shadow[0].color.a, 0.5);
        let (reversed, _) = state.update(initial.clone(), &transition, midway, px(16.));
        assert_eq!(reversed.box_shadow, middle.box_shadow);
        let (end, running) = state.update(
            initial.clone(),
            &transition,
            midway + Duration::from_millis(100),
            px(16.),
        );
        assert!(!running);
        assert!(end.box_shadow.is_empty());
        let mut colors = StyleTransitionState::new(&initial, now);
        let (style, running) = colors.update(
            target.clone(),
            &StyleTransition::colors(Animation::new(Duration::from_millis(100))),
            now,
            px(16.),
        );
        assert_eq!(style.box_shadow, target.box_shadow);
        assert!(!running);
    }

    #[gpui::test]
    fn ring_transition_preserves_its_property_whitelist(cx: &mut TestAppContext) {
        let now = cx.executor().now();
        let transition = StyleTransition::ring(Animation::new(Duration::from_millis(150)));
        let initial = crate::Style::default();
        let mut target = initial.clone();
        target.outline_width = px(3.).into();
        target.outline_color = Some(crate::blue());
        target.background = Some(crate::red().into());
        target.border_color = Some(crate::red());
        target.translation.x = px(9.).into();
        target.opacity = Some(0.5);
        let mut state = StyleTransitionState::new(&initial, now);
        let (start, _) = state.update(target.clone(), &transition, now, px(16.));
        assert_eq!(start.background, target.background);
        assert_eq!(start.border_color, target.border_color);
        assert_eq!(start.translation, target.translation);
        assert_eq!(start.opacity, target.opacity);
        assert_eq!(start.outline_width, initial.outline_width);
        let (middle, running) = state.update(
            target.clone(),
            &transition,
            now + Duration::from_millis(75),
            px(16.),
        );
        assert!(running);
        assert_eq!(middle.outline_width.to_pixels(px(16.)), px(1.5));
        let background_transition =
            StyleTransition::ring_background(Animation::new(Duration::from_millis(150)));
        let mut state = StyleTransitionState::new(&initial, now);
        let (start, _) = state.update(target.clone(), &background_transition, now, px(16.));
        assert_eq!(start.background, initial.background);
        assert_eq!(start.border_color, target.border_color);
    }

    #[gpui::test]
    fn definite_size_transition_interpolates_relative_progress_width(cx: &mut TestAppContext) {
        let now = cx.executor().now();
        let animation = StyleTransition::new(Animation::new(Duration::from_millis(150)));
        let mut initial = crate::Style::default();
        initial.size.width = crate::relative(0.13).into();
        let mut target = initial.clone();
        target.size.width = crate::relative(0.66).into();
        let mut state = StyleTransitionState::new(&initial, now);
        state.update(target.clone(), &animation, now, px(16.));
        let (middle, running) = state.update(
            target.clone(),
            &animation,
            now + Duration::from_millis(75),
            px(16.),
        );
        assert!(running);
        let crate::Length::Definite(crate::DefiniteLength::Fraction(fraction)) = middle.size.width
        else {
            panic!("relative width changed its coordinate space")
        };
        assert!((fraction - 0.395).abs() < 0.00001);
        let (end, running) = state.update(
            target.clone(),
            &animation,
            now + Duration::from_millis(150),
            px(16.),
        );
        assert!(!running);
        assert_eq!(end.size.width, target.size.width);
        assert_eq!(
            transition_length(px(10.).into(), px(30.).into(), 0.5, px(16.)),
            crate::Length::from(px(20.))
        );
    }

    #[gpui::test]
    fn colors_transition_keeps_geometry_and_opacity_immediate(cx: &mut TestAppContext) {
        let now = cx.executor().now();
        let animation = StyleTransition::colors(Animation::new(Duration::from_millis(150)));
        let mut initial = crate::Style::default();
        initial.background = Some(crate::red().into());
        initial.text.color = Some(crate::red());
        let mut target = initial.clone();
        target.background = Some(crate::blue().into());
        target.text.color = Some(crate::blue());
        target.translation.x = px(12.).into();
        target.outline_width = px(3.).into();
        target.outline_color = Some(crate::blue());
        target.opacity = Some(0.5);
        let mut state = StyleTransitionState::new(&initial, now);
        let (start, running) = state.update(target.clone(), &animation, now, px(16.));
        assert!(running);
        assert_eq!(start.text.color, initial.text.color);
        assert_eq!(start.translation, target.translation);
        assert_eq!(start.outline_width, target.outline_width);
        assert_eq!(start.outline_color, target.outline_color);
        assert_eq!(start.opacity, target.opacity);
        let (middle, _) = state.update(
            target.clone(),
            &animation,
            now + Duration::from_millis(75),
            px(16.),
        );
        assert_ne!(middle.text.color, initial.text.color);
        assert_ne!(middle.text.color, target.text.color);
        let (end, running) = state.update(
            target.clone(),
            &animation,
            now + Duration::from_millis(150),
            px(16.),
        );
        assert!(!running);
        assert_eq!(end.text.color, target.text.color);
    }

    struct TransitionTestView {
        x: f32,
    }
    impl Render for TransitionTestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size(px(100.)).child(
                div()
                    .id("thumb")
                    .size(px(16.))
                    .bg(crate::red())
                    .translate_x(px(self.x))
                    .transition(StyleTransition::transform(
                        Animation::new(Duration::from_millis(150))
                            .with_easing(cubic_bezier(0.4, 0., 0.2, 1.)),
                    )),
            )
        }
    }

    #[gpui::test]
    fn style_transition_animates_real_element_and_reduce_motion_settles_it(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| TransitionTestView { x: 0. });
        let position = |cx: &mut crate::VisualTestContext| {
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                window
                    .painted_quads()
                    .into_iter()
                    .find(|q| q.background.as_solid() == Some(crate::red()))
                    .unwrap()
                    .bounds
                    .origin
                    .x
                    .0
                    / window.scale_factor()
            })
        };
        assert_eq!(position(cx), 0.);
        view.update(cx, |view, cx| {
            view.x = 14.;
            cx.notify();
        });
        assert_eq!(position(cx), 0.);
        cx.executor().advance_clock(Duration::from_millis(75));
        let x = position(cx);
        assert!(
            x > 0. && x < 14.,
            "Expected an intermediate thumb position, got {x}"
        );
        cx.update(|_, cx| cx.set_reduce_motion(true));
        assert_eq!(position(cx), 14.);
    }

    #[gpui::test]
    fn style_transition_preserves_mount_and_retargets_from_current_position(
        cx: &mut TestAppContext,
    ) {
        let now = cx.executor().now();
        let animation = StyleTransition::new(
            Animation::new(Duration::from_millis(150)).with_easing(cubic_bezier(0.4, 0., 0.2, 1.)),
        );
        let initial = crate::Style::default();
        let mut target = initial.clone();
        target.translation.x = px(14.).into();
        target.background = Some(crate::white().into());
        let mut state = StyleTransitionState::new(&initial, now);
        let (mounted, running) = state.update(initial.clone(), &animation, now, px(16.));
        assert!(!running);
        assert_eq!(mounted.translation.x, initial.translation.x);
        state.update(target.clone(), &animation, now, px(16.));
        let middle_time = now + Duration::from_millis(75);
        let (middle, running) = state.update(target.clone(), &animation, middle_time, px(16.));
        assert!(running);
        let middle_x = middle.translation.x.resolve(px(100.), px(16.)).0;
        assert!((middle_x - 14. * 0.7755613).abs() < 0.001);
        let (reversed, _) = state.update(initial.clone(), &animation, middle_time, px(16.));
        assert_eq!(reversed.translation.x, middle.translation.x);
        let (end, running) = state.update(
            initial.clone(),
            &animation,
            middle_time + Duration::from_millis(150),
            px(16.),
        );
        assert!(!running);
        assert_eq!(end.translation.x, initial.translation.x);
        let (settled, running) = state.update(
            initial,
            &animation,
            middle_time + Duration::from_secs(1),
            px(16.),
        );
        assert!(!running);
        assert_eq!(settled.translation.x, end.translation.x);
    }

    #[gpui::test]
    fn transform_transition_changes_color_immediately_and_only_animates_geometry(
        cx: &mut TestAppContext,
    ) {
        let now = cx.executor().now();
        let animation = StyleTransition::transform(Animation::new(Duration::from_millis(150)));
        let initial = crate::Style::default();
        let mut target = initial.clone();
        target.translation.x = px(14.).into();
        target.background = Some(crate::white().into());
        let mut state = StyleTransitionState::new(&initial, now);
        let (start, _) = state.update(target.clone(), &animation, now, px(16.));
        assert_eq!(start.background, target.background);
        assert_eq!(start.translation.x, initial.translation.x);
        let (middle, _) = state.update(
            target.clone(),
            &animation,
            now + Duration::from_millis(75),
            px(16.),
        );
        assert_eq!(middle.background, target.background);
        assert_eq!(middle.translation.x.resolve(px(100.), px(16.)), px(7.));
    }

    #[test]
    fn color_transition_uses_premultiplied_oklab_and_exact_endpoints() {
        assert_eq!(
            transition_color(Some(crate::red()), Some(crate::blue()), 0.),
            Some(crate::red())
        );
        assert_eq!(
            transition_color(Some(crate::red()), Some(crate::blue()), 1.),
            Some(crate::blue())
        );
        let middle = transition_color(Some(crate::black()), Some(crate::white()), 0.5).unwrap();
        let rgba = crate::Rgba::from(middle);
        assert!((rgba.r - 0.3885729).abs() < 0.0001);
        assert!((rgba.g - rgba.r).abs() < 0.0001);
        let faded = transition_color(None, Some(crate::red()), 0.5).unwrap();
        assert!((faded.a - 0.5).abs() < 0.0001);
    }

    struct AnimationTestView {
        rendered_deltas: Rc<RefCell<Vec<f32>>>,
        max_fps: Option<f32>,
    }

    struct SyncedAnimationTestView {
        show_second: bool,
        first_deltas: Rc<RefCell<Vec<f32>>>,
        second_deltas: Rc<RefCell<Vec<f32>>>,
    }

    struct SpringAnimationTestView {
        target: Pixels,
        initial: Option<Pixels>,
        playback: SpringPlayback,
        rendered_values: Rc<RefCell<Vec<Pixels>>>,
    }

    impl Render for SpringAnimationTestView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let rendered_values = self.rendered_values.clone();
            let mut animation = SpringAnimation::new(SpringConfig::new(100.0, 2.0, 1.0))
                .to(self.target)
                .with_epsilon(0.01)
                .playback(self.playback);
            if let Some(initial) = self.initial {
                animation = animation.from(initial);
            }
            div().with_spring("spring-animation", animation, move |this, value| {
                rendered_values.borrow_mut().push(value);
                this.left(value)
            })
        }
    }

    impl Render for SyncedAnimationTestView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let record_deltas = |deltas: Rc<RefCell<Vec<f32>>>| {
                move |this, delta| {
                    deltas.borrow_mut().push(delta);
                    this
                }
            };
            div()
                .size_full()
                .child(div().size(px(10.)).with_animation(
                    "first-synced-animation",
                    Animation::new(Duration::from_secs(1)).repeat_synced(),
                    record_deltas(self.first_deltas.clone()),
                ))
                .when(self.show_second, |this| {
                    this.child(div().size(px(10.)).with_animation(
                        "second-synced-animation",
                        Animation::new(Duration::from_secs(1)).repeat_synced(),
                        record_deltas(self.second_deltas.clone()),
                    ))
                })
        }
    }

    impl Render for AnimationTestView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let rendered_deltas = self.rendered_deltas.clone();
            // The throttled variant syncs to the shared clock so the deltas
            // follow the test scheduler's clock rather than wall time.
            let mut animation = Animation::new(Duration::from_secs(1));
            if let Some(max_fps) = self.max_fps {
                animation = animation.repeat_synced().with_max_fps(max_fps);
            } else {
                animation = animation.repeat();
            }
            div().size_full().child(div().size(px(10.)).with_animation(
                "repeating-animation",
                animation,
                move |this, delta| {
                    rendered_deltas.borrow_mut().push(delta);
                    this
                },
            ))
        }
    }

    fn open_test_window(
        cx: &mut TestAppContext,
    ) -> (Rc<RefCell<Vec<f32>>>, WindowHandle<AnimationTestView>) {
        open_test_window_with_max_fps(cx, None)
    }

    fn open_test_window_with_max_fps(
        cx: &mut TestAppContext,
        max_fps: Option<f32>,
    ) -> (Rc<RefCell<Vec<f32>>>, WindowHandle<AnimationTestView>) {
        let rendered_deltas = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let rendered_deltas = rendered_deltas.clone();
            move |_, _| AnimationTestView {
                rendered_deltas,
                max_fps,
            }
        });
        cx.run_until_parked();
        (rendered_deltas, window)
    }

    fn simulate_next_frame<V: Render>(window: &WindowHandle<V>, cx: &mut TestAppContext) -> usize {
        let callback_count = window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap();
        cx.run_until_parked();
        callback_count
    }
    // Before parent-animation-element, using .with_animation
    // would not allow chaining .parent after. This is just a
    // build check that we can call div().id().with_animation().child()
    #[test]
    fn test_animation_parent() {
        div()
            .id("id")
            //
            .with_animation(
                "animation",
                Animation::new(Duration::from_secs(1)),
                |el, _t| {
                    //
                    el
                },
            )
            .child(
                //
                div(),
            );
    }

    #[test]
    fn test_spring_animation_parent() {
        div()
            .id("id")
            .with_spring(
                "spring-animation",
                SpringAnimation::new(SpringConfig::new(100.0, 10.0, 1.0))
                    .to(px(10.0))
                    .from(px(0.0)),
                |element, value| element.left(value),
            )
            .child(div());
    }

    #[gpui::test]
    fn test_spring_animation_preserves_velocity_when_retargeted(cx: &mut TestAppContext) {
        let rendered_values = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.0), px(100.0)), {
            let rendered_values = rendered_values.clone();
            move |_, _| SpringAnimationTestView {
                target: px(0.0),
                initial: None,
                playback: SpringPlayback::Running,
                rendered_values,
            }
        });
        cx.run_until_parked();
        assert_eq!(*rendered_values.borrow(), vec![px(0.0)]);

        window
            .update(cx, |view, _, cx| {
                view.target = px(100.0);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();

        cx.executor().advance_clock(Duration::from_millis(50));
        assert!(simulate_next_frame(&window, cx) > 0);
        let value_before_retargeting = *rendered_values.borrow().last().unwrap();
        assert!(value_before_retargeting > px(0.0));
        assert!(value_before_retargeting < px(100.0));
        let expected = SpringConfig::new(100.0, 2.0, 1.0)
            .step(
                SpringState {
                    position: 0.0,
                    velocity: 0.0,
                },
                100.0,
                0.05,
            )
            .position;
        assert!(
            (value_before_retargeting.0 - expected).abs() < 0.0001,
            "The spring must advance by the scheduler's 50ms: actual={value_before_retargeting:?}, expected={expected}"
        );

        window
            .update(cx, |view, _, cx| {
                view.target = px(0.0);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();

        cx.executor().advance_clock(Duration::from_millis(5));
        assert!(simulate_next_frame(&window, cx) > 0);
        let value_after_retargeting = *rendered_values.borrow().last().unwrap();
        assert!(value_after_retargeting > value_before_retargeting);
    }

    #[gpui::test]
    fn test_paused_spring_resumes_with_its_velocity(cx: &mut TestAppContext) {
        let rendered_values = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.0), px(100.0)), {
            let rendered_values = rendered_values.clone();
            move |_, _| SpringAnimationTestView {
                target: px(0.0),
                initial: None,
                playback: SpringPlayback::Running,
                rendered_values,
            }
        });
        cx.run_until_parked();

        window
            .update(cx, |view, _, cx| {
                view.target = px(100.0);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(50));
        assert!(simulate_next_frame(&window, cx) > 0);

        window
            .update(cx, |view, _, cx| {
                view.target = px(0.0);
                view.playback = SpringPlayback::Paused;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        let paused_value = *rendered_values.borrow().last().unwrap();

        cx.executor().advance_clock(Duration::from_millis(500));
        assert!(simulate_next_frame(&window, cx) > 0);
        assert_eq!(*rendered_values.borrow().last().unwrap(), paused_value);
        assert_eq!(simulate_next_frame(&window, cx), 0);

        window
            .update(cx, |view, _, cx| {
                view.playback = SpringPlayback::Running;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(5));
        assert!(simulate_next_frame(&window, cx) > 0);
        assert!(*rendered_values.borrow().last().unwrap() > paused_value);
    }

    #[gpui::test]
    fn test_stopped_spring_resumes_without_velocity(cx: &mut TestAppContext) {
        let rendered_values = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.0), px(100.0)), {
            let rendered_values = rendered_values.clone();
            move |_, _| SpringAnimationTestView {
                target: px(0.0),
                initial: None,
                playback: SpringPlayback::Running,
                rendered_values,
            }
        });
        cx.run_until_parked();

        window
            .update(cx, |view, _, cx| {
                view.target = px(1_000_000.0);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(50));
        assert!(simulate_next_frame(&window, cx) > 0);

        window
            .update(cx, |view, _, cx| {
                view.target = px(0.0);
                view.playback = SpringPlayback::Stopped;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        let stopped_value = *rendered_values.borrow().last().unwrap();

        cx.executor().advance_clock(Duration::from_millis(500));
        assert!(simulate_next_frame(&window, cx) > 0);
        assert_eq!(*rendered_values.borrow().last().unwrap(), stopped_value);
        assert_eq!(simulate_next_frame(&window, cx), 0);

        window
            .update(cx, |view, _, cx| {
                view.target = stopped_value;
                view.playback = SpringPlayback::Running;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        assert_eq!(*rendered_values.borrow().last().unwrap(), stopped_value);
        assert_eq!(simulate_next_frame(&window, cx), 0);
    }

    #[gpui::test]
    fn test_cancelled_and_completed_springs_resolve_their_endpoints(cx: &mut TestAppContext) {
        let rendered_values = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.0), px(100.0)), {
            let rendered_values = rendered_values.clone();
            move |_, _| SpringAnimationTestView {
                target: px(100.0),
                initial: Some(px(20.0)),
                playback: SpringPlayback::Running,
                rendered_values,
            }
        });
        cx.run_until_parked();
        assert_eq!(*rendered_values.borrow(), vec![px(20.0)]);

        cx.executor().advance_clock(Duration::from_millis(50));
        assert!(simulate_next_frame(&window, cx) > 0);
        assert!(*rendered_values.borrow().last().unwrap() > px(20.0));

        window
            .update(cx, |view, _, cx| {
                view.playback = SpringPlayback::Cancelled;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        assert_eq!(*rendered_values.borrow().last().unwrap(), px(20.0));
        assert!(simulate_next_frame(&window, cx) > 0);
        assert_eq!(simulate_next_frame(&window, cx), 0);

        window
            .update(cx, |view, _, cx| {
                view.playback = SpringPlayback::Completed;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        assert_eq!(*rendered_values.borrow().last().unwrap(), px(100.0));
        assert_eq!(simulate_next_frame(&window, cx), 0);
    }

    #[gpui::test]
    fn test_spring_animation_respects_reduced_motion(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let rendered_values = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.0), px(100.0)), {
            let rendered_values = rendered_values.clone();
            move |_, _| SpringAnimationTestView {
                target: px(100.0),
                initial: None,
                playback: SpringPlayback::Running,
                rendered_values,
            }
        });
        cx.run_until_parked();

        assert_eq!(*rendered_values.borrow(), vec![px(100.0)]);
        assert_eq!(simulate_next_frame(&window, cx), 0);
    }

    #[gpui::test]
    fn test_repeating_animation_schedules_animation_frames(cx: &mut TestAppContext) {
        let (rendered_deltas, window) = open_test_window(cx);

        assert_eq!(rendered_deltas.borrow().len(), 1);

        for expected_frames in 2..=3 {
            assert_eq!(simulate_next_frame(&window, cx), 1);
            assert_eq!(rendered_deltas.borrow().len(), expected_frames);
        }
    }

    #[gpui::test]
    fn test_max_fps_schedules_timer_driven_frames(cx: &mut TestAppContext) {
        let (rendered_deltas, window) = open_test_window_with_max_fps(cx, Some(10.0));

        // The test scheduler's clock jitters forward slightly on each poll,
        // so compare against expectations loosely.
        let assert_deltas_approx_eq = |expected: &[f32]| {
            let actual = rendered_deltas.borrow();
            assert_eq!(actual.len(), expected.len(), "deltas: {actual:?}");
            for (actual, expected) in actual.iter().zip(expected) {
                assert!(
                    (actual - expected).abs() < 1e-2,
                    "expected {expected}, got {actual}"
                );
            }
        };

        assert_deltas_approx_eq(&[0.0]);

        // No per-frame callback is scheduled; re-renders are timer-driven.
        assert_eq!(simulate_next_frame(&window, cx), 0);
        assert_deltas_approx_eq(&[0.0]);

        cx.executor().advance_clock(Duration::from_millis(105));
        cx.run_until_parked();
        assert_deltas_approx_eq(&[0.0, 0.105]);

        cx.executor().advance_clock(Duration::from_millis(105));
        cx.run_until_parked();
        assert_deltas_approx_eq(&[0.0, 0.105, 0.21]);
    }

    #[gpui::test]
    fn test_synced_animations_share_phase_across_elements(cx: &mut TestAppContext) {
        let first_deltas = Rc::new(RefCell::new(Vec::new()));
        let second_deltas = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let first_deltas = first_deltas.clone();
            let second_deltas = second_deltas.clone();
            move |_, _| SyncedAnimationTestView {
                show_second: false,
                first_deltas,
                second_deltas,
            }
        });
        cx.run_until_parked();

        assert_eq!(*first_deltas.borrow(), vec![0.0]);

        cx.executor().advance_clock(Duration::from_millis(250));
        simulate_next_frame(&window, cx);
        assert_eq!(*first_deltas.borrow(), vec![0.0, 0.25]);

        // The second element mounts a quarter through the cycle, yet renders
        // the shared phase rather than starting at zero.
        window
            .update(cx, |view, _, cx| {
                view.show_second = true;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(250));
        simulate_next_frame(&window, cx);

        assert_eq!(*second_deltas.borrow().last().unwrap(), 0.5);
        assert_eq!(
            *first_deltas.borrow().last().unwrap(),
            *second_deltas.borrow().last().unwrap()
        );
        assert!(second_deltas.borrow().iter().all(|delta| *delta > 0.0));

        // The phase wraps around each full cycle.
        cx.executor().advance_clock(Duration::from_millis(2250));
        simulate_next_frame(&window, cx);
        assert_eq!(*first_deltas.borrow().last().unwrap(), 0.75);

        // Sub-second precision survives months of uptime: converting the raw
        // elapsed time to f32 would round 0.25 away entirely.
        cx.executor()
            .advance_clock(Duration::from_secs(300 * 24 * 60 * 60) + Duration::from_millis(500));
        simulate_next_frame(&window, cx);
        assert_eq!(*first_deltas.borrow().last().unwrap(), 0.25);
    }

    #[gpui::test]
    fn test_reduce_motion_renders_single_static_frame(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (rendered_deltas, window) = open_test_window(cx);

        assert_eq!(*rendered_deltas.borrow(), vec![0.0]);

        assert_eq!(simulate_next_frame(&window, cx), 0);
        assert_eq!(*rendered_deltas.borrow(), vec![0.0]);
    }
}

#[cfg(test)]
mod property_set_tests {
    use super::*;
    use crate::{Context, InteractiveElement, Render, StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, canvas, div, px};
    use StyleTransitionProperty::*;

    fn transition() -> StyleTransition {
        StyleTransition::new(Animation::new(Duration::from_millis(80)))
            .properties([Background, TextColor, CornerRadii, BoxShadow, Opacity])
            .reduced_motion(StyleTransitionReducedMotion::OpacityOnly)
    }
    #[crate::test]
    fn selected_visual_properties_animate_while_geometry_and_border_snap(cx: &mut TestAppContext) {
        let now = cx.executor().now();
        let mut initial = crate::Style::default();
        initial.opacity = Some(1.);
        initial.background = Some(crate::red().into());
        initial.text.color = Some(crate::red());
        initial.corner_radii = crate::Corners::all(px(2.)).map(|value| (*value).into());
        let mut target = initial.clone();
        target.opacity = Some(0.);
        target.background = Some(crate::blue().into());
        target.text.color = Some(crate::blue());
        target.border_color = Some(crate::blue());
        target.corner_radii = crate::Corners::all(px(6.)).map(|value| (*value).into());
        target.size.width = px(200.).into();
        target.translation.x = px(20.).into();
        target.box_shadow =
            vec![crate::BoxShadow::new(px(0.), px(8.), crate::blue()).blur_radius(px(8.))];
        let mut state = StyleTransitionState::new(&initial, now);
        let transition = transition();
        state.update(target.clone(), &transition, now, px(16.));
        let (middle, running) = state.update(
            target.clone(),
            &transition,
            now + Duration::from_millis(40),
            px(16.),
        );
        assert!(running);
        assert_eq!(middle.opacity, Some(0.5));
        assert_eq!(middle.corner_radii.top_left.to_pixels(px(16.)), px(4.));
        assert_ne!(middle.background, initial.background);
        assert_ne!(middle.background, target.background);
        assert_eq!(middle.box_shadow[0].blur_radius, px(4.));
        assert_eq!(middle.size, target.size);
        assert_eq!(middle.translation, target.translation);
        assert_eq!(middle.border_color, target.border_color);
        let (settled, running) = state.update(
            target.clone(),
            &transition,
            now + Duration::from_millis(80),
            px(16.),
        );
        assert!(!running);
        assert_eq!(settled.corner_radii, target.corner_radii);
    }
    #[crate::test]
    fn every_selected_channel_starts_and_settles_without_other_changed_properties(
        cx: &mut TestAppContext,
    ) {
        let now = cx.executor().now();
        let initial = crate::Style::default();
        let properties = [
            Background,
            TextColor,
            BorderColor,
            CornerRadii,
            BoxShadow,
            Opacity,
            Translation,
            Size,
            OutlineColor,
            OutlineWidth,
            FontWeight,
            FontVariations,
        ];
        for property in properties {
            let mut target = initial.clone();
            match property {
                Background => target.background = Some(crate::white().into()),
                TextColor => target.text.color = Some(crate::white()),
                BorderColor => target.border_color = Some(crate::white()),
                CornerRadii => target.corner_radii = crate::Corners::all(px(8.)).map(|value| (*value).into()),
                BoxShadow => {
                    target.box_shadow = vec![crate::BoxShadow::new(px(0.), px(4.), crate::white())]
                }
                Opacity => target.opacity = Some(0.5),
                Translation => target.translation.x = px(4.).into(),
                Size => target.size.width = px(30.).into(),
                OutlineColor => target.outline_color = Some(crate::white()),
                OutlineWidth => target.outline_width = px(3.).into(),
                FontWeight => target.text.font_weight = Some(crate::FontWeight(700.)),
                FontVariations => {
                    target.text.font_variations =
                        Some(crate::FontVariations::new([(crate::FontAxis::WEIGHT, 700.)]).unwrap())
                }
            }
            let animation = StyleTransition::new(Animation::new(Duration::from_millis(80)))
                .properties([property]);
            assert!(
                changed_or_unsettled(&initial, &target, &animation),
                "{property:?}"
            );
            let mut state = StyleTransitionState::new(&initial, now);
            assert!(
                state.update(target.clone(), &animation, now, px(16.)).1,
                "{property:?}"
            );
            assert!(
                !state
                    .update(target, &animation, now + Duration::from_millis(80), px(16.))
                    .1,
                "{property:?}"
            );
        }
        let combined =
            StyleTransition::text_shadow_background(Animation::new(Duration::from_millis(80)));
        let mut shadow = initial.clone();
        shadow.box_shadow = vec![crate::BoxShadow::new(px(0.), px(4.), crate::white())];
        assert!(changed_or_unsettled(&initial, &shadow, &combined));
        let mut background = initial.clone();
        background.background = Some(crate::white().into());
        assert!(changed_or_unsettled(&initial, &background, &combined));
    }
    #[crate::test]
    fn reduced_motion_policy_changes_preserve_current_opacity_and_snap_other_channels(
        cx: &mut TestAppContext,
    ) {
        let now = cx.executor().now();
        let mut initial = crate::Style::default();
        initial.opacity = Some(1.);
        let mut target = initial.clone();
        target.opacity = Some(0.);
        target.translation.x = px(30.).into();
        target.background = Some(crate::white().into());
        let animation = StyleTransition::new(Animation::new(Duration::from_millis(80)))
            .reduced_motion(StyleTransitionReducedMotion::OpacityOnly);
        let mut state = StyleTransitionState::new(&initial, now);
        state.update(target.clone(), &animation, now, px(16.));
        let halfway = now + Duration::from_millis(40);
        let (before, _) = state.update(target.clone(), &animation, halfway, px(16.));
        let reduced = animation.for_motion_preference(true);
        let (after, running) = state.update(target.clone(), &reduced, halfway, px(16.));
        assert_eq!(after.opacity, before.opacity);
        assert_eq!(after.translation, target.translation);
        assert_eq!(after.background, target.background);
        assert!(running);
        let resumed_at = halfway + Duration::from_millis(40);
        let (before_resume, _) = state.update(target.clone(), &reduced, resumed_at, px(16.));
        let (resumed, _) = state.update(target.clone(), &animation, resumed_at, px(16.));
        assert_eq!(resumed.opacity, before_resume.opacity);
        assert_eq!(resumed.translation, target.translation);
        assert!(
            !state
                .update(
                    target.clone(),
                    &animation,
                    resumed_at + Duration::from_millis(80),
                    px(16.)
                )
                .1
        );
        let snap = StyleTransition::opacity(Animation::new(Duration::from_millis(80)))
            .for_motion_preference(true);
        assert!(!snap.properties.contains(Opacity));
        assert!(
            !StyleTransition::new(Animation::new(Duration::from_millis(80)))
                .properties([TextColor])
                .reduced_motion(StyleTransitionReducedMotion::OpacityOnly)
                .for_motion_preference(true)
                .animates_text_color()
        );
    }
    #[crate::test]
    fn legacy_visual_constructor_does_not_add_corner_radius_interpolation(cx: &mut TestAppContext) {
        let now = cx.executor().now();
        let initial = crate::Style::default();
        let mut target = initial.clone();
        target.corner_radii = crate::Corners::all(px(8.)).map(|value| (*value).into());
        let mut state = StyleTransitionState::new(&initial, now);
        let (value, running) = state.update(
            target.clone(),
            &StyleTransition::new(Animation::new(Duration::from_millis(80))),
            now,
            px(16.),
        );
        assert_eq!(value.corner_radii, target.corner_radii);
        assert!(!running);
    }

    struct Example {
        opacity: f32,
        x: f32,
        painted: Rc<Cell<(f32, f32)>>,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let painted = self.painted.clone();
            div()
                .id("opacity-only")
                .size(px(40.))
                .opacity(self.opacity)
                .translate_x(px(self.x))
                .transition(
                    StyleTransition::new(Animation::new(Duration::from_millis(80)))
                        .properties([Opacity, Translation])
                        .reduced_motion(StyleTransitionReducedMotion::OpacityOnly),
                )
                .child(
                    canvas(
                        |bounds, window, _| window.element_to_window(bounds).origin.x.0,
                        move |_, x, window, _| painted.set((window.element_opacity(), x)),
                    )
                    .size_full(),
                )
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }
    #[crate::test]
    fn real_reduced_motion_element_fades_without_translation_and_stops_frames(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let painted = Rc::new(Cell::new((0., 0.)));
        let output = painted.clone();
        let (view, cx) = cx.add_window_view(move |_, _| Example {
            opacity: 1.,
            x: 0.,
            painted,
        });
        draw(cx);
        view.update(cx, |view, cx| {
            view.opacity = 0.;
            view.x = 20.;
            cx.notify();
        });
        draw(cx);
        assert_eq!(output.get(), (1., 20.));
        cx.executor().advance_clock(Duration::from_millis(40));
        draw(cx);
        assert!((output.get().0 - 0.5).abs() < 0.001);
        assert_eq!(output.get().1, 20.);
        cx.executor().advance_clock(Duration::from_millis(41));
        draw(cx);
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        draw(cx);
        assert_eq!(output.get().0, 0.);
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
    }
}
