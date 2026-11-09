use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px, svg};
use kinu_ui::{
    Accordion, AccordionItem, AccordionSelection, Button, CollapsiblePanel, ColorScheme,
    PanelRetention, PanelTransition,
};
use std::time::{Duration, Instant};

const ICON_DURATION: Duration = Duration::from_millis(100);
const PANEL_DURATION: Duration = Duration::from_millis(150);
const PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"><path d="M1.5 8h13M8 14.5v-13"/></svg>"##;

pub struct MultipleAccordion {
    selection: AccordionSelection<u8>,
    rotations: [Rotation; 3],
}
impl MultipleAccordion {
    pub fn new() -> Self {
        Self {
            selection: AccordionSelection::Multiple(Vec::new()),
            rotations: [Rotation {
                from: 0.,
                to: 0.,
                started: None,
            }; 3],
        }
    }
    fn item(
        &self,
        index: u8,
        label: &'static str,
        content: &'static str,
        window: &Window,
        cx: &gpui::App,
    ) -> AccordionItem<u8> {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let rotation = self.rotations[index as usize];
        let angle = if cx.reduce_motion() {
            rotation.to
        } else {
            rotation.value(cx.background_executor().now())
        };
        let item = AccordionItem::new(
            ("item", index as usize),
            index,
            Button::new(("trigger", index as usize))
                .accessibility_label(label)
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .gap(px(16.))
                .px(px(12.))
                .py(px(8.))
                .rounded_none()
                .text_color(foreground)
                .text_size(px(14.))
                .font_weight(gpui::FontWeight::NORMAL)
                .line_height(px(20.))
                .hover(move |s| s.bg(hover))
                .focus_visible(move |s| s.outline_width(px(2.)).outline_color(foreground))
                .child(label)
                .child(
                    svg()
                        .data(PLUS.as_bytes())
                        .size(px(16.))
                        .flex_none()
                        .text_color(foreground)
                        .with_transformation(gpui::Transformation::rotate(gpui::radians(angle))),
                ),
            CollapsiblePanel::new(PanelRetention::KeepMounted)
                .transition(PanelTransition::Timed(PANEL_DURATION))
                .text_size(px(14.))
                .line_height(px(20.))
                .child(div().px(px(12.)).py(px(8.)).child(content)),
        );
        if index > 0 {
            item.border_t_1().border_color(foreground)
        } else {
            item
        }
    }
}
impl Render for MultipleAccordion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        if !cx.reduce_motion() && self.rotations.iter().any(|rotation| rotation.active(now)) {
            window.request_animation_frame();
        }
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        Accordion::new("faq", self.selection.clone())
            .heading_level(3)
            .w_full()
            .max_w(px(320.))
            .border_1()
            .border_color(foreground)
            .text_color(foreground)
            .item(self.item(
                0,
                "What is Kinu UI?",
                "Kinu UI provides unstyled controls for native Rust applications.",
                window,
                cx,
            ))
            .item(self.item(
                1,
                "How do I get started?",
                "Choose a primitive, copy its example, and adapt it to your application.",
                window,
                cx,
            ))
            .item(self.item(
                2,
                "Can I use it for my project?",
                "Use the primitives to compose the interface your project needs.",
                window,
                cx,
            ))
            .on_change(
                cx.listener(|this, selection: &AccordionSelection<u8>, _, cx| {
                    let now = cx.background_executor().now();
                    this.rotations = std::array::from_fn(|index| {
                        this.rotations[index].retarget(
                            if selection.is_open(&(index as u8)) {
                                std::f32::consts::FRAC_PI_4
                            } else {
                                0.
                            },
                            now,
                        )
                    });
                    this.selection = selection.clone();
                    cx.notify();
                }),
            )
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
        // Ease-out interpolation uses cubic-bezier(0, 0, 0.58, 1).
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
