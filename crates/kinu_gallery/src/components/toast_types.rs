use crate::ui::button::{Button, ButtonVariant};
use crate::ui::toast::{
    ToastKind, ToastManager, ToastMessage, ToastPriority, ToastTimeout, toast_motion, toaster,
};
use gpui::{AppContext, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use std::time::Duration;
pub struct TypesToastExample {
    manager: Entity<ToastManager>,
}
impl TypesToastExample {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            manager: cx.new(|cx| ToastManager::new(toast_motion(cx))),
        }
    }
}
impl Render for TypesToastExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut buttons = div().flex().flex_wrap().gap(px(8.));
        for (label, kind, description, priority) in [
            (
                "Default",
                ToastKind::Default,
                "Event has been created.",
                ToastPriority::Normal,
            ),
            (
                "Success",
                ToastKind::Success,
                "Event has been created.",
                ToastPriority::Normal,
            ),
            (
                "Info",
                ToastKind::Info,
                "Arrive 10 minutes before the event.",
                ToastPriority::Normal,
            ),
            (
                "Warning",
                ToastKind::Warning,
                "The event cannot start before 8:00 AM.",
                ToastPriority::Normal,
            ),
            (
                "Error",
                ToastKind::Error,
                "The event could not be created.",
                ToastPriority::High,
            ),
        ] {
            let manager = self.manager.clone();
            buttons = buttons.child(
                Button::new(label)
                    .variant(ButtonVariant::Outline)
                    .label(label)
                    .on_click(move |_, _, cx| {
                        manager.update(cx, |manager, cx| {
                            manager.add(
                                ToastMessage::new(
                                    "",
                                    Some(description.into()),
                                    kind,
                                    ToastTimeout::After(Duration::from_secs(5)),
                                )
                                .priority(priority),
                                cx,
                            );
                        });
                    }),
            );
        }
        buttons.child(toaster("typed-toaster", self.manager.clone(), window, cx))
    }
}
