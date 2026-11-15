use std::time::{Duration, Instant};

/// Visual axes affected by a popup's scale animation; layout stays unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupMotionAxes {
    Both,
    Horizontal,
    Vertical,
}

impl PopupMotionAxes {
    pub(crate) fn factors(self, scale: f32) -> gpui::Point<f32> {
        match self {
            Self::Both => gpui::point(scale, scale),
            Self::Horizontal => gpui::point(scale, 1.),
            Self::Vertical => gpui::point(1., scale),
        }
    }
}

/// Presentation-only animation parameters. Visibility and input ownership remain controlled.
#[derive(Clone)]
pub struct PopupMotion {
    pub enter: gpui::Animation,
    pub exit: gpui::Animation,
    pub initial_opacity: f32,
    pub initial_scale: f32,
    pub enter_offset: gpui::Pixels,
    pub exit_offset: gpui::Pixels,
    pub origin: PopupTransformOrigin,
}

/// Independent opacity animation for a modal backdrop.
#[derive(Clone)]
pub struct PopupFade {
    pub enter: gpui::Animation,
    pub exit: gpui::Animation,
    pub initial_opacity: f32,
}

pub(crate) struct PopupFadeState {
    from: f32,
    to: f32,
    animation: gpui::Animation,
    started: Instant,
}
impl PopupFadeState {
    pub(crate) fn new(from: f32, to: f32, animation: gpui::Animation, now: Instant) -> Self {
        assert!(
            animation.oneshot && !animation.synced,
            "popup fade requires a one-shot animation"
        );
        Self {
            from,
            to,
            animation,
            started: now,
        }
    }
    pub(crate) fn value(&self, now: Instant, reduced: bool) -> f32 {
        if reduced || self.finished(now) {
            return self.to;
        }
        let progress = (now.saturating_duration_since(self.started).as_secs_f32()
            / self.animation.duration.as_secs_f32())
        .clamp(0., 1.);
        (self.from + (self.to - self.from) * (self.animation.easing)(progress)).clamp(0., 1.)
    }
    pub(crate) fn finished(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) >= self.animation.duration
    }
}

/// How anchored surfaces choose their cross-axis animation origin.
#[derive(Clone, Copy, Debug)]
pub enum PopupTransformOrigin {
    Aligned,
    Anchor { padding: gpui::Pixels },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PopupMotionValue {
    pub opacity: f32,
    pub scale: f32,
    pub offset: gpui::Pixels,
    pub offset_fraction: f32,
}

impl PopupMotionValue {
    pub(crate) fn visible() -> Self {
        Self {
            opacity: 1.,
            scale: 1.,
            offset: gpui::px(0.),
            offset_fraction: 0.,
        }
    }
}

pub(crate) struct PopupMotionState {
    from: PopupMotionValue,
    to: PopupMotionValue,
    animation: gpui::Animation,
    started: Instant,
    edge_weights: Option<(f32, f32)>,
}

impl PopupMotionState {
    pub(crate) fn new(
        from: PopupMotionValue,
        to: PopupMotionValue,
        animation: gpui::Animation,
        now: Instant,
    ) -> Self {
        assert!(
            animation.oneshot && !animation.synced,
            "popup motion requires a one-shot animation"
        );
        Self {
            from,
            to,
            animation,
            started: now,
            edge_weights: None,
        }
    }

    pub(crate) fn with_edge_weights(mut self, from: f32, to: f32) -> Self {
        self.edge_weights = Some((from, to));
        self
    }

    pub(crate) fn edge_weight(&self, now: Instant, reduced: bool) -> f32 {
        let Some((from, to)) = self.edge_weights else {
            return 1.;
        };
        if reduced || self.finished(now) {
            return to;
        }
        let progress = (now.saturating_duration_since(self.started).as_secs_f32()
            / self.animation.duration.as_secs_f32())
        .clamp(0., 1.);
        from + (to - from) * (self.animation.easing)(progress)
    }

    pub(crate) fn value_with_edge(
        &self,
        now: Instant,
        reduced: bool,
        displacement: gpui::Pixels,
    ) -> PopupMotionValue {
        let mut value = self.value(now, reduced);
        value.offset += displacement * self.edge_weight(now, reduced);
        value
    }

    pub(crate) fn value(&self, now: Instant, reduced: bool) -> PopupMotionValue {
        if reduced || self.finished(now) {
            return self.to;
        }
        let progress = (now.saturating_duration_since(self.started).as_secs_f32()
            / self.animation.duration.as_secs_f32())
        .clamp(0., 1.);
        let amount = (self.animation.easing)(progress);
        PopupMotionValue {
            opacity: (self.from.opacity + (self.to.opacity - self.from.opacity) * amount)
                .clamp(0., 1.),
            scale: (self.from.scale + (self.to.scale - self.from.scale) * amount).max(0.),
            offset: self.from.offset + (self.to.offset - self.from.offset) * amount,
            offset_fraction: self.from.offset_fraction
                + (self.to.offset_fraction - self.from.offset_fraction) * amount,
        }
    }

    pub(crate) fn finished(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) >= self.animation.duration
    }
}

/// Whether the application currently requests a popup to be visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupVisibility {
    Hidden,
    Visible,
}

/// An application's chosen lifetime for closing content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupExit {
    Immediate,
    Timed(Duration),
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupPhase {
    Unmounted,
    Open,
    Closing,
}

/// Identifies one closing animation so an obsolete completion cannot close a reopened popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopupExitToken(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupCompletionError {
    NotMounted,
    WrongWindow,
    NotClosing,
    ObsoleteExit,
}

impl std::fmt::Display for PopupCompletionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NotMounted => "the popup owning this action is no longer mounted",
            Self::WrongWindow => "the popup action belongs to a different window",
            Self::NotClosing => "the popup is not currently closing",
            Self::ObsoleteExit => "the completion token belongs to an obsolete popup exit",
        })
    }
}
impl std::error::Error for PopupCompletionError {}

/// Retains closing content without retaining its input handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopupPresence {
    phase: PopupPhase,
    generation: u64,
    deadline: Option<Instant>,
}

impl PopupPresence {
    pub fn new(visibility: PopupVisibility) -> Self {
        Self {
            phase: match visibility {
                PopupVisibility::Hidden => PopupPhase::Unmounted,
                PopupVisibility::Visible => PopupPhase::Open,
            },
            generation: 0,
            deadline: None,
        }
    }

    pub fn phase(self) -> PopupPhase {
        self.phase
    }

    pub fn is_present(self) -> bool {
        self.phase != PopupPhase::Unmounted
    }

    pub fn is_interactive(self) -> bool {
        self.phase == PopupPhase::Open
    }

    pub fn exit_token(self) -> Option<PopupExitToken> {
        (self.phase == PopupPhase::Closing).then_some(PopupExitToken(self.generation))
    }

    pub(crate) fn needs_animation_frame(self) -> bool {
        self.deadline.is_some()
    }

    /// Applies a new controlled visibility without restarting an existing exit.
    pub fn with_visibility(
        self,
        visibility: PopupVisibility,
        exit: PopupExit,
        now: Instant,
    ) -> Self {
        let current = self.at(now);
        match (visibility, current.phase) {
            (PopupVisibility::Visible, PopupPhase::Open)
            | (PopupVisibility::Hidden, PopupPhase::Unmounted | PopupPhase::Closing) => current,
            (PopupVisibility::Visible, _) => Self {
                phase: PopupPhase::Open,
                deadline: None,
                ..current
            },
            (PopupVisibility::Hidden, PopupPhase::Open) => {
                let generation = current
                    .generation
                    .checked_add(1)
                    .expect("popup exit generation exhausted");
                match exit {
                    PopupExit::Immediate | PopupExit::Timed(Duration::ZERO) => Self {
                        phase: PopupPhase::Unmounted,
                        generation,
                        deadline: None,
                    },
                    PopupExit::Timed(duration) => Self {
                        phase: PopupPhase::Closing,
                        generation,
                        deadline: Some(
                            now.checked_add(duration)
                                .expect("popup exit deadline exceeds the clock range"),
                        ),
                    },
                    PopupExit::Manual => Self {
                        phase: PopupPhase::Closing,
                        generation,
                        deadline: None,
                    },
                }
            }
        }
    }

    /// Samples the deadline using the caller's monotonic clock.
    pub fn at(self, now: Instant) -> Self {
        if self.deadline.is_some_and(|deadline| now >= deadline) {
            Self {
                phase: PopupPhase::Unmounted,
                deadline: None,
                ..self
            }
        } else {
            self
        }
    }

    /// Completes the exact exit that issued the token.
    pub fn complete_exit(self, token: PopupExitToken) -> Result<Self, PopupCompletionError> {
        if token.0 != self.generation {
            return Err(PopupCompletionError::ObsoleteExit);
        }
        if self.phase != PopupPhase::Closing {
            return Err(PopupCompletionError::NotClosing);
        }
        Ok(Self {
            phase: PopupPhase::Unmounted,
            deadline: None,
            ..self
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_retains_content_but_stops_input_until_the_exact_deadline() {
        let now = Instant::now();
        let duration = Duration::from_millis(150);
        let closing = PopupPresence::new(PopupVisibility::Visible).with_visibility(
            PopupVisibility::Hidden,
            PopupExit::Timed(duration),
            now,
        );
        assert_eq!(closing.phase(), PopupPhase::Closing);
        assert!(closing.is_present());
        assert!(!closing.is_interactive());
        assert!(
            closing
                .at(now + duration - Duration::from_nanos(1))
                .is_present()
        );
        let ended = closing.at(now + duration);
        assert_eq!(ended.phase(), PopupPhase::Unmounted);
        assert!(!ended.is_present());
        assert_eq!(ended.at(now + duration * 2), ended);
    }

    #[test]
    fn repeated_hidden_renders_do_not_extend_the_exit() {
        let now = Instant::now();
        let exit = PopupExit::Timed(Duration::from_millis(150));
        let closing = PopupPresence::new(PopupVisibility::Visible).with_visibility(
            PopupVisibility::Hidden,
            exit,
            now,
        );
        let repeated = closing.with_visibility(
            PopupVisibility::Hidden,
            exit,
            now + Duration::from_millis(100),
        );
        assert_eq!(
            repeated.at(now + Duration::from_millis(150)).phase(),
            PopupPhase::Unmounted
        );
    }

    #[test]
    fn reopening_cancels_an_exit_and_rejects_its_late_completion() {
        let now = Instant::now();
        let closing = PopupPresence::new(PopupVisibility::Visible).with_visibility(
            PopupVisibility::Hidden,
            PopupExit::Manual,
            now,
        );
        let first_exit = closing.exit_token().unwrap();
        let reopened = closing.with_visibility(PopupVisibility::Visible, PopupExit::Manual, now);
        assert!(reopened.is_interactive());
        assert_eq!(
            reopened.complete_exit(first_exit),
            Err(PopupCompletionError::NotClosing)
        );
        let second_close =
            reopened.with_visibility(PopupVisibility::Hidden, PopupExit::Manual, now);
        assert_eq!(
            second_close.complete_exit(first_exit),
            Err(PopupCompletionError::ObsoleteExit)
        );
        assert_eq!(
            second_close
                .complete_exit(second_close.exit_token().unwrap())
                .unwrap()
                .phase(),
            PopupPhase::Unmounted
        );
    }

    #[test]
    fn manual_exit_waits_for_its_completion_and_zero_duration_is_immediate() {
        let now = Instant::now();
        let open = PopupPresence::new(PopupVisibility::Visible);
        let closing = open.with_visibility(PopupVisibility::Hidden, PopupExit::Manual, now);
        assert!(closing.at(now + Duration::from_secs(3600)).is_present());
        let finished = closing
            .complete_exit(closing.exit_token().unwrap())
            .unwrap();
        assert!(!finished.is_present());
        for exit in [PopupExit::Immediate, PopupExit::Timed(Duration::ZERO)] {
            assert!(
                !open
                    .with_visibility(PopupVisibility::Hidden, exit, now)
                    .is_present()
            );
        }
    }
}

#[cfg(test)]
mod motion_tests {
    use super::{PopupMotionState, PopupMotionValue};
    use gpui::{Animation, linear, px};
    use std::time::{Duration, Instant};

    fn hidden(offset: f32) -> PopupMotionValue {
        PopupMotionValue {
            opacity: 0.,
            scale: 0.95,
            offset: px(offset),
            offset_fraction: 0.,
        }
    }
    fn animation() -> Animation {
        Animation::new(Duration::from_millis(100)).with_easing(linear)
    }

    #[test]
    fn resolved_edge_motion_uses_absolute_closed_bounds_and_preserves_reversals() {
        let start = Instant::now();
        let closed = PopupMotionValue {
            offset: px(2.),
            offset_fraction: 1.,
            ..PopupMotionValue::visible()
        };
        let entry = PopupMotionState::new(closed, PopupMotionValue::visible(), animation(), start)
            .with_edge_weights(0., 1.);
        let height = px(120.);
        let snap = px(60.);
        let position = |value: PopupMotionValue| value.offset + height * value.offset_fraction;
        assert_eq!(
            position(entry.value_with_edge(start, false, snap)),
            px(122.)
        );
        let middle = start + Duration::from_millis(50);
        let current = entry.value_with_edge(middle, false, snap);
        assert_eq!(position(current), px(91.));
        assert_eq!(
            position(entry.value_with_edge(start + Duration::from_millis(100), false, snap)),
            snap
        );
        let closing =
            PopupMotionState::new(current, closed, animation(), middle).with_edge_weights(0., 0.);
        assert_eq!(
            position(closing.value_with_edge(middle, false, px(0.))),
            px(91.)
        );
        let reversal = middle + Duration::from_millis(40);
        let current = closing.value_with_edge(reversal, false, px(0.));
        let reopening =
            PopupMotionState::new(current, PopupMotionValue::visible(), animation(), reversal)
                .with_edge_weights(0., 1.);
        assert_eq!(
            position(reopening.value_with_edge(reversal, false, snap)),
            position(current)
        );
        assert_eq!(
            position(reopening.value_with_edge(reversal + Duration::from_millis(100), false, snap)),
            snap
        );
    }

    #[test]
    fn interrupted_entry_close_and_reopen_preserve_the_current_visual_value() {
        let start = Instant::now();
        let entry =
            PopupMotionState::new(hidden(8.), PopupMotionValue::visible(), animation(), start);
        let closing_at = start + Duration::from_millis(40);
        let interrupted = entry.value(closing_at, false);
        assert!(interrupted.opacity > 0. && interrupted.opacity < 1.);
        assert!(interrupted.scale > 0.95 && interrupted.scale < 1.);
        assert!(interrupted.offset > px(0.) && interrupted.offset < px(8.));
        let closing = PopupMotionState::new(interrupted, hidden(0.), animation(), closing_at);
        assert_eq!(closing.value(closing_at, false), interrupted);
        let reopening_at = closing_at + Duration::from_millis(30);
        let closing_value = closing.value(reopening_at, false);
        assert!(closing_value.opacity < interrupted.opacity);
        let reopened = PopupMotionState::new(
            closing_value,
            PopupMotionValue::visible(),
            animation(),
            reopening_at,
        );
        assert_eq!(reopened.value(reopening_at, false), closing_value);
        assert!(!reopened.finished(reopening_at + Duration::from_millis(99)));
        assert_eq!(
            reopened.value(reopening_at + Duration::from_millis(100), false),
            PopupMotionValue::visible()
        );
        assert!(reopened.finished(reopening_at + Duration::from_millis(100)));
    }

    #[test]
    fn entry_travels_eight_pixels_but_a_settled_exit_has_no_slide() {
        let start = Instant::now();
        let entry =
            PopupMotionState::new(hidden(8.), PopupMotionValue::visible(), animation(), start);
        assert_eq!(entry.value(start, false), hidden(8.));
        assert_eq!(
            entry.value(start + Duration::from_millis(50), false).offset,
            px(4.)
        );
        let entered_at = start + Duration::from_millis(100);
        assert_eq!(entry.value(entered_at, false), PopupMotionValue::visible());
        let exit = PopupMotionState::new(
            PopupMotionValue::visible(),
            hidden(0.),
            animation(),
            entered_at,
        );
        let middle = exit.value(entered_at + Duration::from_millis(50), false);
        assert_eq!(middle.offset, px(0.));
        assert_eq!(middle.opacity, 0.5);
        assert!((middle.scale - 0.975).abs() < 0.00001);
        assert_eq!(
            exit.value(entered_at + Duration::from_millis(100), false),
            hidden(0.)
        );
    }

    #[test]
    fn reduced_motion_and_zero_duration_return_exact_endpoints() {
        let now = Instant::now();
        let entry =
            PopupMotionState::new(hidden(8.), PopupMotionValue::visible(), animation(), now);
        assert_eq!(entry.value(now, true), PopupMotionValue::visible());
        let exit = PopupMotionState::new(PopupMotionValue::visible(), hidden(0.), animation(), now);
        assert_eq!(exit.value(now, true), hidden(0.));
        let immediate = PopupMotionState::new(
            hidden(8.),
            PopupMotionValue::visible(),
            Animation::new(Duration::ZERO),
            now,
        );
        assert!(immediate.finished(now));
        assert_eq!(immediate.value(now, false), PopupMotionValue::visible());
    }
}

#[cfg(test)]
mod backdrop_fade_tests {
    use super::*;
    #[test]
    fn opacity_retargets_from_the_sample_and_preserves_exact_endpoints() {
        let start = Instant::now();
        let animation = gpui::Animation::new(Duration::from_millis(150));
        let entering = PopupFadeState::new(0., 1., animation.clone(), start);
        assert_eq!(entering.value(start, false), 0.);
        let interrupted = start + Duration::from_millis(60);
        let opacity = entering.value(interrupted, false);
        assert!(opacity > 0. && opacity < 1.);
        let closing = PopupFadeState::new(opacity, 0., animation.clone(), interrupted);
        assert_eq!(closing.value(interrupted, false), opacity);
        let reopened = interrupted + Duration::from_millis(40);
        let opacity = closing.value(reopened, false);
        let entering_again = PopupFadeState::new(opacity, 1., animation, reopened);
        assert_eq!(entering_again.value(reopened, false), opacity);
        assert_eq!(
            entering_again.value(reopened + Duration::from_millis(150), false),
            1.
        );
        assert_eq!(closing.value(interrupted, true), 0.);
        let immediate = PopupFadeState::new(0., 1., gpui::Animation::new(Duration::ZERO), start);
        assert_eq!(immediate.value(start, false), 1.);
    }
}
