use gpui::{
    Context, Hsla, IntoElement, Oklcha, Render, Task, Window, div, prelude::*, px, relative,
};
use kinu_ui::{ColorScheme, Progress, ProgressState};
use std::time::{Duration, Instant};

const UPDATE_INTERVAL: Duration = Duration::from_secs(1);
const TRANSITION_DURATION: Duration = Duration::from_millis(500);

pub struct BasicProgress {
    value: f64,
    transition: WidthTransition,
    task: Option<Task<()>>,
}
impl BasicProgress {
    pub fn new() -> Self {
        Self {
            value: 20.,
            transition: WidthTransition {
                from: 20.,
                to: 20.,
                started: None,
            },
            task: None,
        }
    }
}
impl Render for BasicProgress {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.task.is_none() && self.value < 100. {
            self.task = Some(cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor().timer(UPDATE_INTERVAL).await;
                    let pending = view
                        .update(cx, |this, cx| {
                            let now = cx.background_executor().now();
                            let next = (this.value + 25.).min(100.);
                            this.transition = WidthTransition {
                                from: this.transition.value(now),
                                to: next,
                                started: Some(now),
                            };
                            this.value = next;
                            if next == 100. {
                                this.task = None;
                            }
                            cx.notify();
                            next < 100.
                        })
                        .expect("Progress example owns its pending task");
                    if !pending {
                        break;
                    }
                }
            }));
        }
        let now = cx.background_executor().now();
        let displayed = if cx.reduce_motion() {
            self.value
        } else {
            self.transition.value(now)
        };
        if !cx.reduce_motion() && self.transition.active(now) {
            window.request_animation_frame();
        }
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let track: Hsla = Oklcha::new(if dark { 0.269 } else { 0.922 }, 0., 0., 1.).into();
        let state = ProgressState::new(Some(self.value), 0., 100.);
        let label = format!("{:.0}%", self.value);
        Progress::new("export", state)
            .accessibility_label("Export data")
            .value_text(label.clone())
            .w(px(240.))
            .max_w_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(foreground)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child("Export data")
                    .child(label),
            )
            .child(
                div().w_full().h(px(4.)).overflow_hidden().bg(track).child(
                    div()
                        .h_full()
                        .w(relative((displayed / 100.) as f32))
                        .bg(foreground),
                ),
            )
    }
}

#[derive(Clone, Copy)]
struct WidthTransition {
    from: f64,
    to: f64,
    started: Option<Instant>,
}
impl WidthTransition {
    fn active(self, now: Instant) -> bool {
        self.from != self.to
            && self
                .started
                .is_some_and(|start| now.saturating_duration_since(start) < TRANSITION_DURATION)
    }
    fn value(self, now: Instant) -> f64 {
        let Some(start) = self.started else {
            return self.to;
        };
        if !self.active(now) {
            return self.to;
        }
        let progress =
            now.saturating_duration_since(start).as_secs_f64() / TRANSITION_DURATION.as_secs_f64();
        let (mut low, mut high): (f64, f64) = (0., 1.);
        for _ in 0..18 {
            let t = (low + high) * 0.5;
            let x = 3. * (1. - t).powi(2) * t * 0.25 + 3. * (1. - t) * t * t * 0.25 + t * t * t;
            if x < progress {
                low = t;
            } else {
                high = t;
            }
        }
        let t = (low + high) * 0.5;
        let eased = 3. * (1. - t).powi(2) * t * 0.1 + 3. * (1. - t) * t * t + t * t * t;
        self.from + (self.to - self.from) * eased
    }
}
