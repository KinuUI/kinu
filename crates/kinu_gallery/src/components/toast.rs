use crate::ui::button::{Button, ButtonVariant};
use crate::ui::toast::{
    ToastAction, ToastActionBehavior, ToastKind, ToastManager, ToastMessage, ToastTimeout,
    toast_motion, toaster,
};
use gpui::{AppContext, Context, Entity, IntoElement, Render, Window, div, prelude::*};
use std::time::Duration;
pub struct BasicToastExample {
    manager: Entity<ToastManager>,
}
impl BasicToastExample {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            manager: cx.new(|cx| ToastManager::new(toast_motion(cx))),
        }
    }
}
impl Render for BasicToastExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let manager = self.manager.clone();
        div()
            .child(
                Button::new("show-toast")
                    .variant(ButtonVariant::Outline)
                    .label("Show Toast")
                    .on_click(move |_, _, cx| {
                        manager.update(cx, |manager, cx| {
                            manager.add(
                                ToastMessage::new(
                                    "Event created",
                                    Some("Sunday, December 3 at 9:00 AM".into()),
                                    ToastKind::Default,
                                    ToastTimeout::After(Duration::from_secs(5)),
                                )
                                .action(ToastAction::new(
                                    "Undo",
                                    ToastActionBehavior::Dismiss,
                                    |_, _| {},
                                )),
                                cx,
                            );
                        });
                    }),
            )
            .child(toaster("event-toaster", self.manager.clone(), window, cx))
    }
}
