use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px, svg};
use kinu_ui::{
    Button, Collapsible, CollapsiblePanel, ColorScheme, PanelRetention, PanelTransition,
};
use std::time::{Duration, Instant};

const ICON_DURATION: Duration = Duration::from_millis(100);
const PANEL_DURATION: Duration = Duration::from_millis(150);
const CARET: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M6 12V4l4.5 4z"/></svg>"##;

pub struct BasicCollapsible {
    open: bool,
    rotation: Rotation,
}
impl BasicCollapsible {
    pub fn new() -> Self {
        Self {
            open: false,
            rotation: Rotation {
                from: 0.,
                to: 0.,
                started: None,
            },
        }
    }
}
impl Render for BasicCollapsible {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        if !cx.reduce_motion() && self.rotation.active(now) {
            window.request_animation_frame();
        }
        let angle = if cx.reduce_motion() {
            self.rotation.to
        } else {
            self.rotation.value(now)
        };
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        Collapsible::new(
            "recovery-keys",
            self.open,
            Button::new("recovery-trigger")
                .accessibility_label("Recovery keys")
                .w_full()
                .h(px(32.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .pl(px(12.))
                .pr(px(8.))
                .border_1()
                .border_color(foreground)
                .rounded_none()
                .bg(background)
                .text_color(foreground)
                .text_size(px(14.))
                .line_height(px(14.))
                .font_weight(gpui::FontWeight::NORMAL)
                .hover(move |style| style.bg(hover))
                .active(move |style| style.bg(active))
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(foreground)
                })
                .child("Recovery keys")
                .child(
                    svg()
                        .data(CARET.as_bytes())
                        .size(px(16.))
                        .flex_none()
                        .text_color(foreground)
                        .with_transformation(gpui::Transformation::rotate(gpui::radians(angle))),
                ),
            CollapsiblePanel::new(PanelRetention::KeepMounted)
                .transition(PanelTransition::Timed(PANEL_DURATION))
                .accessibility_label("Recovery keys")
                .flex()
                .flex_col()
                .justify_end()
                .text_size(px(14.))
                .line_height(px(20.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .px(px(14.))
                        .py(px(8.))
                        .child("alien-bean-pasta")
                        .child("wild-irish-burrito")
                        .child("horse-battery-staple"),
                ),
        )
        .w(px(192.))
        .min_h(px(144.))
        .flex()
        .flex_col()
        .justify_center()
        .text_color(foreground)
        .on_open_change(cx.listener(|this, open: &bool, _, cx| {
            this.rotation = this.rotation.retarget(
                if *open {
                    std::f32::consts::FRAC_PI_2
                } else {
                    0.
                },
                cx.background_executor().now(),
            );
            this.open = *open;
            cx.notify();
        }))
    }
}

#[derive(Clone, Copy)]
struct Rotation {
    from: f32,
    to: f32,
    started: Option<Instant>,
}
impl Rotation {
    fn active(self, now: Instant) -> bool {
        self.from != self.to
            && self
                .started
                .is_some_and(|start| now.saturating_duration_since(start) < ICON_DURATION)
    }
    fn value(self, now: Instant) -> f32 {
        let Some(start) = self.started else {
            return self.to;
        };
        if !self.active(now) {
            return self.to;
        }
        let progress =
            now.saturating_duration_since(start).as_secs_f32() / ICON_DURATION.as_secs_f32();
        let (mut low, mut high) = (0., 1.);
        for _ in 0..18 {
            let t = (low + high) * 0.5;
            let x = 3. * (1. - t) * t * t * 0.58 + t * t * t;
            if x < progress {
                low = t;
            } else {
                high = t;
            }
        }
        let t = (low + high) * 0.5;
        let eased = 3. * (1. - t) * t * t + t * t * t;
        self.from + (self.to - self.from) * eased
    }
    fn retarget(self, to: f32, now: Instant) -> Self {
        if self.to == to {
            return self;
        }
        Self {
            from: self.value(now),
            to,
            started: Some(now),
        }
    }
}
