use gpui::{
    Axis, Context, Hsla, IntoElement, Oklcha, Render, StyleRefinement, Window, div, prelude::*, px,
};
use kinu_ui::{
    ColorScheme, ScrollArea, ScrollAreaAxes, ScrollAreaContent, ScrollAreaCorner,
    ScrollAreaScrollbar, ScrollAreaState, ScrollAreaThumb, ScrollAreaViewport,
};
use std::time::{Duration, Instant};

pub struct BothScrollbars {
    opacity: [Opacity; 2],
}
impl BothScrollbars {
    pub fn new() -> Self {
        Self {
            opacity: [Opacity::hidden(); 2],
        }
    }
}
impl Render for BothScrollbars {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        if !cx.reduce_motion() && self.opacity.iter().any(|opacity| opacity.active(now)) {
            window.request_animation_frame();
        }
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let cell: Hsla = Oklcha::new(if dark { 0.269 } else { 0.922 }, 0., 0., 1.).into();
        let cell_text: Hsla = Oklcha::new(if dark { 0.708 } else { 0.439 }, 0., 0., 1.).into();
        let track = gpui::hsla(0., 0., if dark { 1. } else { 0. }, 0.12);
        let grid = div()
            .grid()
            .grid_cols(10)
            .gap(px(12.))
            .w(px(1108.))
            .children((1..=100).map(|number| {
                div()
                    .size(px(100.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(cell)
                    .text_color(cell_text)
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(number.to_string())
            }));
        let content = ScrollAreaContent::new()
            .w(px(1144.))
            .pt(px(12.))
            .pl(px(12.))
            .pr(px(24.))
            .pb(px(24.))
            .child(grid);
        let viewport = ScrollAreaViewport::new()
            .axes(ScrollAreaAxes::Both)
            .accessibility_label("Number grid")
            .border_1()
            .border_color(foreground)
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(-1.))
                    .outline_color(foreground)
            })
            .child(content);
        let mut area = ScrollArea::new("numbers", viewport)
            .size(px(320.))
            .max_w_full();
        for (index, axis) in [Axis::Horizontal, Axis::Vertical].into_iter().enumerate() {
            let opacity = if cx.reduce_motion() {
                self.opacity[index].to
            } else {
                self.opacity[index].value(now)
            };
            let thumb = ScrollAreaThumb::new().bg(foreground);
            let thumb = match axis {
                Axis::Horizontal => thumb.h_full(),
                Axis::Vertical => thumb.w_full(),
            };
            let scrollbar = ScrollAreaScrollbar::new(axis, thumb)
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
                });
            let scrollbar = match axis {
                Axis::Horizontal => scrollbar.h(px(16.)),
                Axis::Vertical => scrollbar.w(px(16.)),
            };
            area = area.scrollbar(scrollbar);
        }
        area.corner(ScrollAreaCorner::new())
            .on_state_change(cx.listener(|this, state: &ScrollAreaState, _, cx| {
                let now = cx.background_executor().now();
                let next = std::array::from_fn(|index| {
                    let axis = [Axis::Horizontal, Axis::Vertical][index];
                    let scrolling = match axis {
                        Axis::Horizontal => state.scrolling_x,
                        Axis::Vertical => state.scrolling_y,
                    };
                    if scrolling {
                        Opacity::shown()
                    } else {
                        this.opacity[index].retarget(
                            if state.hovering || state.dragging == Some(axis) {
                                1.
                            } else {
                                0.
                            },
                            now,
                        )
                    }
                });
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
