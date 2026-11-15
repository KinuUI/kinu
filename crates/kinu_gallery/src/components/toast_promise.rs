use crate::ui::button::{Button, ButtonVariant};
use crate::ui::toast::{
    ToastKind, ToastManager, ToastManagerError, ToastMessage, ToastTimeout, toast_motion, toaster,
};
use gpui::{AppContext, Context, Entity, IntoElement, Render, Task, Window, div, prelude::*};
use std::time::Duration;
pub struct PromiseToastExample {
    manager: Entity<ToastManager>,
    tasks: Vec<Task<()>>,
}
impl PromiseToastExample {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            manager: cx.new(|cx| ToastManager::new(toast_motion(cx))),
            tasks: Vec::new(),
        }
    }
}
impl Render for PromiseToastExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                Button::new("create-event")
                    .variant(ButtonVariant::Outline)
                    .label("Create Event")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let id = this.manager.update(cx, |manager, cx| {
                            manager.add(
                                ToastMessage::new(
                                    "",
                                    Some("Creating event…".into()),
                                    ToastKind::Loading,
                                    ToastTimeout::Persistent,
                                ),
                                cx,
                            )
                        });
                        this.tasks.push(cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_secs(2)).await;
                            if this.upgrade().is_none() {
                                return;
                            }
                            this.update(cx, |this, cx| {
                                let result = this.manager.update(cx, |manager, cx| {
                                    manager.update(
                                        id,
                                        ToastMessage::new(
                                            "",
                                            Some("Event created.".into()),
                                            ToastKind::Success,
                                            ToastTimeout::After(Duration::from_secs(5)),
                                        ),
                                        cx,
                                    )
                                });
                                match result {
                                    Ok(()) => {}
                                    Err(ToastManagerError::Missing(_)) => {}
                                }
                            })
                            .expect("Mounted preview owns its completion task");
                        }));
                    })),
            )
            .child(toaster("async-toaster", self.manager.clone(), window, cx))
    }
}
