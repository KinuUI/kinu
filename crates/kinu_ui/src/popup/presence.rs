use std::time::{Duration, Instant};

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
