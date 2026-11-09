use gpui::{Context, IntoElement, Oklcha, Render, Window, div, prelude::*, px};
use kinu_ui::{ColorScheme, Field, FieldLabel, Switch};
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(150);

pub struct BasicSwitch {
    checked: bool,
    motion: Motion,
}
impl BasicSwitch {
    pub fn new() -> Self {
        Self {
            checked: true,
            motion: Motion {
                from: 1.,
                to: 1.,
                started: None,
            },
        }
    }
}
impl Render for BasicSwitch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        let progress = if cx.reduce_motion() {
            self.motion.to
        } else {
            if self.motion.active(now) {
                window.request_animation_frame();
            }
            self.motion.value(now)
        };
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink = Oklcha::new(0.145, 0., 0., 1.);
        let white = Oklcha::new(1., 0., 0., 1.);
        let foreground: gpui::Hsla = if dark { white } else { ink }.into();
        let track: gpui::Hsla = if dark {
            ink.mix(white, progress as f64)
        } else {
            white.mix(ink, progress as f64)
        }
        .into();
        let thumb: gpui::Hsla = if dark {
            white.mix(ink, progress as f64)
        } else {
            ink.mix(white, progress as f64)
        }
        .into();
        let control = Switch::new("notifications-control", self.checked)
            .w(px(36.))
            .h(px(20.))
            .flex_none()
            .flex()
            .p(px(2.))
            .border_1()
            .border_color(foreground)
            .bg(track)
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(2.))
                    .outline_color(foreground)
            })
            .child(
                div()
                    .size(px(14.))
                    .flex_none()
                    .relative()
                    .left(px(16. * progress))
                    .bg(thumb),
            )
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                let now = cx.background_executor().now();
                this.motion = Motion {
                    from: this.motion.value(now),
                    to: if *checked { 1. } else { 0. },
                    started: Some(now),
                };
                this.checked = *checked;
                cx.notify();
            }));
        Field::new("notifications-field", control)
            .label(FieldLabel::new("Notifications"))
            .flex()
            .flex_row_reverse()
            .items_center()
            .gap(px(8.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(foreground)
    }
}
#[derive(Clone, Copy)]
struct Motion {
    from: f32,
    to: f32,
    started: Option<Instant>,
}
impl Motion {
    fn active(self, now: Instant) -> bool {
        self.from != self.to
            && self
                .started
                .is_some_and(|start| now.saturating_duration_since(start) < DURATION)
    }
    fn value(self, now: Instant) -> f32 {
        let Some(start) = self.started else {
            return self.to;
        };
        if !self.active(now) {
            return self.to;
        }
        let progress = now.saturating_duration_since(start).as_secs_f32() / DURATION.as_secs_f32();
        // Ease interpolation uses cubic-bezier(0.25, 0.1, 0.25, 1).
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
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
