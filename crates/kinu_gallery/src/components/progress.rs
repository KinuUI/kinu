use crate::ui::progress::Progress;
use gpui::{Context, Render, Task, Window, prelude::*, relative};
use kinu_ui::ProgressState;
use std::time::Duration;

pub struct BasicProgressExample {
    value: f64,
    task: Option<Task<()>>,
}

impl BasicProgressExample {
    pub fn new() -> Self {
        Self {
            value: 13.,
            task: None,
        }
    }
}

impl Render for BasicProgressExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.task.is_none() {
            self.task = Some(cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                view.update(cx, |this, cx| {
                    this.value = 66.;
                    cx.notify();
                })
                .expect("Progress view owns its pending timer");
            }));
        }
        Progress::new("loading", ProgressState::new(Some(self.value), 0., 100.))
            .accessibility_label("Loading")
            .w(relative(0.6))
    }
}
