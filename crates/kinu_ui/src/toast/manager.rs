use super::ToastTimeout;
use gpui::{Animation, App, Context, SharedString, Task, Window};
use std::{collections::VecDeque, fmt, rc::Rc, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(pub(crate) u64);
impl ToastId {
    pub fn value(self) -> u64 {
        self.0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Default,
    Success,
    Info,
    Warning,
    Error,
    Loading,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastPriority {
    Normal,
    High,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastSwipeDirection {
    Up,
    Down,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastDismissReason {
    Programmatic,
    Timeout,
    Action,
    Swipe(ToastSwipeDirection),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastActionBehavior {
    KeepOpen,
    Dismiss,
}
#[derive(Clone)]
pub struct ToastAction {
    pub label: SharedString,
    pub behavior: ToastActionBehavior,
    pub(crate) activate: Rc<dyn Fn(&mut Window, &mut App)>,
}
impl ToastAction {
    pub fn new(
        label: impl Into<SharedString>,
        behavior: ToastActionBehavior,
        activate: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            behavior,
            activate: Rc::new(activate),
        }
    }
}
#[derive(Clone)]
pub struct ToastMessage {
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub kind: ToastKind,
    pub timeout: ToastTimeout,
    pub action: Option<ToastAction>,
    pub priority: ToastPriority,
}
impl ToastMessage {
    pub fn new(
        title: impl Into<SharedString>,
        description: Option<SharedString>,
        kind: ToastKind,
        timeout: ToastTimeout,
    ) -> Self {
        Self {
            title: title.into(),
            description,
            kind,
            timeout,
            action: None,
            priority: ToastPriority::Normal,
        }
    }
    pub fn action(mut self, action: ToastAction) -> Self {
        self.action = Some(action);
        self
    }
    pub fn priority(mut self, priority: ToastPriority) -> Self {
        self.priority = priority;
        self
    }
}
/// Presentation data supplied by the caller; stack rules remain native.
#[derive(Clone)]
pub struct ToastMotion {
    pub transition: Animation,
    pub height_transition: Animation,
    pub content_transition: Animation,
    pub gap: gpui::Pixels,
    pub peek: gpui::Pixels,
    pub scale_step: f32,
    pub visible_limit: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastManagerError {
    Missing(ToastId),
}
impl fmt::Display for ToastManagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(id) => write!(f, "Toast {} is not present in this manager", id.0),
        }
    }
}
impl std::error::Error for ToastManagerError {}
#[derive(Clone, Copy, Debug)]
pub(crate) enum Phase {
    Active,
    Closing {
        started: Instant,
        reason: ToastDismissReason,
    },
}
pub(crate) struct Entry {
    pub id: ToastId,
    pub message: ToastMessage,
    pub phase: Phase,
    removal: Option<Task<()>>,
}
/// Caller-owned ordered notification state. No App global or window singleton is used.
pub struct ToastManager {
    pub(crate) entries: VecDeque<Entry>,
    next: u64,
    pub(crate) motion: ToastMotion,
}
impl ToastManager {
    pub fn new(motion: ToastMotion) -> Self {
        assert!(
            motion.visible_limit > 0,
            "Toast visible_limit must be positive"
        );
        assert!(
            motion.scale_step.is_finite() && (0. ..=1.).contains(&motion.scale_step),
            "Toast scale_step must be finite and between zero and one"
        );
        Self {
            entries: VecDeque::new(),
            next: 0,
            motion,
        }
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn add(&mut self, message: ToastMessage, cx: &mut Context<Self>) -> ToastId {
        self.next = self
            .next
            .checked_add(1)
            .expect("Toast identifiers exhausted");
        let id = ToastId(self.next);
        self.entries.push_back(Entry {
            id,
            message,
            phase: Phase::Active,
            removal: None,
        });
        cx.notify();
        id
    }
    pub fn get(&self, id: ToastId) -> Result<&ToastMessage, ToastManagerError> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.message)
            .ok_or(ToastManagerError::Missing(id))
    }
    pub fn update(
        &mut self,
        id: ToastId,
        message: ToastMessage,
        cx: &mut Context<Self>,
    ) -> Result<(), ToastManagerError> {
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or(ToastManagerError::Missing(id))?;
        entry.message = message;
        cx.notify();
        Ok(())
    }
    pub fn dismiss(
        &mut self,
        id: ToastId,
        reason: ToastDismissReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), ToastManagerError> {
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or(ToastManagerError::Missing(id))?;
        if matches!(entry.phase, Phase::Closing { .. }) {
            return Ok(());
        }
        entry.phase = Phase::Closing {
            started: cx.background_executor().now(),
            reason,
        };
        let duration = if cx.reduce_motion() {
            std::time::Duration::ZERO
        } else {
            self.motion.transition.duration
        };
        entry.removal = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(duration).await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.entries.retain(|entry| entry.id != id);
                cx.notify();
            });
        }));
        cx.notify();
        Ok(())
    }
    pub fn dismiss_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self
            .entries
            .iter()
            .map(|entry| entry.id)
            .collect::<Vec<_>>();
        for id in ids {
            self.dismiss(id, ToastDismissReason::Programmatic, window, cx)
                .expect("Collected toast exists");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, TestAppContext, px};
    use std::time::Duration;
    fn motion() -> ToastMotion {
        ToastMotion {
            transition: Animation::new(Duration::from_millis(500)),
            height_transition: Animation::new(Duration::from_millis(150)),
            content_transition: Animation::new(Duration::from_millis(250)),
            gap: px(12.),
            peek: px(12.),
            scale_step: 0.1,
            visible_limit: 3,
        }
    }
    fn message(title: &str) -> ToastMessage {
        ToastMessage::new(
            title.to_owned(),
            None,
            ToastKind::Default,
            ToastTimeout::Persistent,
        )
    }
    #[gpui::test]
    fn updates_preserve_identity_order_and_report_missing_ids(cx: &mut TestAppContext) {
        let manager = cx.new(|_| ToastManager::new(motion()));
        manager.update(cx, |manager, cx| {
            let first = manager.add(message("First"), cx);
            let second = manager.add(message("Second"), cx);
            manager.update(first, message("Updated"), cx).unwrap();
            assert_eq!(manager.get(first).unwrap().title.as_ref(), "Updated");
            assert_eq!(
                manager
                    .entries
                    .iter()
                    .map(|entry| entry.id)
                    .collect::<Vec<_>>(),
                vec![first, second]
            );
            assert_eq!(
                manager.update(ToastId(900), message("Missing"), cx),
                Err(ToastManagerError::Missing(ToastId(900)))
            );
            assert_eq!(manager.len(), 2);
        });
    }
    #[gpui::test]
    fn caller_owned_managers_keep_independent_messages(cx: &mut TestAppContext) {
        let a = cx.new(|_| ToastManager::new(motion()));
        let b = cx.new(|_| ToastManager::new(motion()));
        let id = a.update(cx, |manager, cx| manager.add(message("A"), cx));
        b.update(cx, |manager, _| {
            assert!(manager.is_empty());
            assert!(matches!(
                manager.get(id),
                Err(ToastManagerError::Missing(_))
            ));
        });
    }
}
