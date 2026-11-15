use gpui::{
    Axis, Context, FocusHandle, Hsla, IntoElement, Oklcha, Render, StyleRefinement, Window,
    prelude::*, px,
};
use kinu_ui::{
    ColorScheme, ScrollArea, ScrollAreaAxes, ScrollAreaContent, ScrollAreaScrollbar,
    ScrollAreaState, ScrollAreaThumb, ScrollAreaViewport, ScrollFade,
};
use std::time::{Duration, Instant};

const PARAGRAPH_1: &str = "Vernacular architecture is building done outside any academic tradition, and without professional guidance. It is not a particular architectural movement or style, but rather a broad category, encompassing a wide range and variety of building types, with differing methods of construction, from around the world, both historical and extant and classical and modern. Vernacular architecture constitutes 95% of the world's built environment, as estimated in 1995 by Amos Rapoport, as measured against the small percentage of new buildings every year designed by architects and built by engineers.";
const PARAGRAPH_2: &str = "This type of architecture usually serves immediate, local needs, is constrained by the materials available in its particular region and reflects local traditions and cultural practices. The study of vernacular architecture does not examine formally schooled architects, but instead that of the design skills and tradition of local builders, who were rarely given any attribution for the work. More recently, vernacular architecture has been examined by designers and the building industry in an effort to be more energy conscious with contemporary design and construction—part of a broader interest in sustainable design.";

pub struct FadeScrollArea {
    opacity: Opacity,
    focus: Option<FocusHandle>,
}
impl FadeScrollArea {
    pub fn new() -> Self {
        Self {
            opacity: Opacity::hidden(),
            focus: None,
        }
    }
}
impl Render for FadeScrollArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        if !cx.reduce_motion() && self.opacity.active(now) {
            window.request_animation_frame();
        }
        let opacity = if cx.reduce_motion() {
            self.opacity.to
        } else {
            self.opacity.value(now)
        };
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let track = gpui::hsla(
            0.,
            0.,
            if dark { 1. } else { 0. },
            if dark { 0.12 } else { 0.08 },
        );
        let focus = self.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        let keyboard_focus = focus.is_focused(window) && window.last_input_was_keyboard();
        let content = ScrollAreaContent::new()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(16.))
            .py(px(8.))
            .pl(px(12.))
            .pr(px(20.))
            .text_size(px(14.))
            .line_height(px(22.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(foreground)
            .child(PARAGRAPH_1)
            .child(PARAGRAPH_2);
        let viewport = ScrollAreaViewport::new()
            .axes(ScrollAreaAxes::Vertical)
            .accessibility_label("Article")
            .bg(background)
            .track_focus(&focus)
            .scroll_fade(ScrollFade::overflow_extent(Axis::Vertical, px(40.)))
            .child(content);
        ScrollArea::new("article", viewport)
            .w(px(384.))
            .max_w_full()
            .h(px(192.))
            .bg(background)
            .when(keyboard_focus, |area| {
                area.outline_width(px(2.)).outline_color(foreground)
            })
            .scrollbar(
                ScrollAreaScrollbar::new(
                    Axis::Vertical,
                    ScrollAreaThumb::new().w_full().bg(foreground),
                )
                .w(px(16.))
                .inset(px(1.))
                .bg(track)
                .state_style(move |_| StyleRefinement {
                    opacity: Some(opacity),
                    ..Default::default()
                })
                .interactive_when(|part| {
                    part.area.hovering
                        || part.scrolling()
                        || part.area.dragging == Some(part.orientation)
                }),
            )
            .on_state_change(cx.listener(|this, state: &ScrollAreaState, _, cx| {
                let next = if state.scrolling_y {
                    Opacity::shown()
                } else {
                    this.opacity.retarget(
                        if state.hovering || state.dragging == Some(Axis::Vertical) {
                            1.
                        } else {
                            0.
                        },
                        cx.background_executor().now(),
                    )
                };
                if next != this.opacity {
                    this.opacity = next;
                    cx.notify();
                }
            }))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Opacity {
    from: f32,
    to: f32,
    started: Option<Instant>,
}
impl Opacity {
    fn hidden() -> Self {
        Self {
            from: 0.,
            to: 0.,
            started: None,
        }
    }
    fn shown() -> Self {
        Self {
            from: 1.,
            to: 1.,
            started: None,
        }
    }
    fn active(self, now: Instant) -> bool {
        self.from != self.to
            && self.started.is_some_and(|start| {
                now.saturating_duration_since(start) < Duration::from_millis(150)
            })
    }
    fn value(self, now: Instant) -> f32 {
        let Some(start) = self.started else {
            return self.to;
        };
        if !self.active(now) {
            return self.to;
        }
        let progress = now.saturating_duration_since(start).as_secs_f32() / 0.15;
        let (mut low, mut high): (f32, f32) = (0., 1.);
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
