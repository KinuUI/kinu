use gpui::{
    BoxShadow, Context, Edges, FontWeight, Hsla, IntoElement, Oklcha, Render, Window, div,
    prelude::*, px, svg,
};
use kinu_ui::{
    ColorScheme, Field, FieldLabel, PopupExit, Select, SelectIcon, SelectItem, SelectItemIndicator,
    SelectItemText, SelectList, SelectPopup, SelectPositioner, SelectTrigger, SelectValue,
    Selection,
};
use std::time::{Duration, Instant};

const CARET: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M11 10H5l3 3.5zm0-4H5l3-3.5z"/></svg>"##;
const CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor"><path d="m2.5 8.5 4 4 7-9"/></svg>"##;

pub struct MultipleSelect {
    value: Selection<&'static str>,
    open: bool,
    animation_open: bool,
    opacity_from: f32,
    opacity_to: f32,
    animation_start: Option<Instant>,
}
impl MultipleSelect {
    pub fn new() -> Self {
        Self {
            value: Selection::Multiple(vec!["javascript", "typescript"]),
            open: false,
            animation_open: false,
            opacity_from: 0.,
            opacity_to: 0.,
            animation_start: None,
        }
    }
}
impl MultipleSelect {
    fn opacity(&self, now: Instant) -> f32 {
        let Some(start) = self.animation_start else {
            return self.opacity_to;
        };
        let elapsed = now.saturating_duration_since(start);
        if elapsed >= Duration::from_millis(100) {
            return self.opacity_to;
        }
        let progress = elapsed.as_secs_f32() / 0.1;
        let (mut low, mut high): (f32, f32) = (0., 1.);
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
        self.opacity_from + (self.opacity_to - self.opacity_from) * eased
    }
}
impl Render for MultipleSelect {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        let current_opacity = self.opacity(now);
        if self.animation_open != self.open {
            self.animation_open = self.open;
            self.opacity_from = current_opacity;
            self.opacity_to = if self.open { 1. } else { 0. };
            self.animation_start = Some(now);
        }
        let opacity = if cx.reduce_motion() {
            self.opacity_to
        } else {
            self.opacity(now)
        };
        if !cx.reduce_motion()
            && self.animation_start.is_some_and(|start| {
                now.saturating_duration_since(start) < Duration::from_millis(100)
            })
        {
            window.request_animation_frame();
        }
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(0.145, 0., 0., 1.).into();
        let white: Hsla = Oklcha::new(1., 0., 0., 1.).into();
        let foreground = if dark { white } else { ink };
        let paper = if dark { ink } else { white };
        let placeholder: Hsla = Oklcha::new(if dark { 0.708 } else { 0.556 }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        let trigger = SelectTrigger::new("language-trigger")
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .min_w(px(224.))
            .h(px(32.))
            .pl(px(8.))
            .pr(px(4.))
            .border_1()
            .border_color(foreground)
            .rounded_none()
            .bg(if self.open { hover } else { paper })
            .text_color(foreground)
            .text_size(px(14.))
            .line_height(gpui::relative(1.))
            .font_weight(FontWeight::NORMAL)
            .whitespace_nowrap()
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active))
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(-1.))
                    .outline_color(foreground)
            })
            .child(
                SelectValue::new("Select languages")
                    .format_labels(|labels| match labels.first() {
                        None => "Select languages".into(),
                        Some(first) if labels.len() == 1 => first.clone(),
                        Some(first) => format!("{} (+{} more)", first, labels.len() - 1).into(),
                    })
                    .text_color(
                        if matches!(&self.value, Selection::Multiple(values) if !values.is_empty())
                        {
                            foreground
                        } else {
                            placeholder
                        },
                    ),
            )
            .child(
                SelectIcon::new()
                    .size(px(16.))
                    .flex_none()
                    .child(svg().data(CARET.as_bytes()).size(px(16.))),
            );
        let mut popup = SelectPopup::new("language-popup")
            .opacity(opacity)
            .scale(0.98 + 0.02 * opacity)
            .min_anchor_width(px(0.))
            .border_1()
            .border_color(foreground)
            .rounded_none()
            .bg(paper)
            .bg_clip_padding()
            .text_color(foreground)
            .font_weight(FontWeight::NORMAL);
        if !dark {
            popup = popup.shadow(vec![BoxShadow::new(
                px(4.),
                px(4.),
                gpui::hsla(0., 0., 0., 0.12),
            )]);
        }
        let open_change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let value_change = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        let mut select = Select::new("language", self.value.clone(), self.open)
            .exit(if cx.reduce_motion() {
                PopupExit::Immediate
            } else {
                PopupExit::Timed(Duration::from_millis(100))
            })
            .trigger(trigger)
            .positioner(
                SelectPositioner::new()
                    .align_item_with_trigger(false)
                    .side_offset(px(4.)),
            )
            .popup(popup)
            .list(
                SelectList::new("language-list")
                    .py(px(4.))
                    .scroll_padding(Edges {
                        top: px(4.),
                        bottom: px(4.),
                        left: px(0.),
                        right: px(0.),
                    }),
            )
            .on_open_change(move |open, _, window, cx| open_change(&open, window, cx))
            .on_value_change(move |value, _, window, cx| value_change(value, window, cx));
        for (value, label) in [
            ("javascript", "JavaScript"),
            ("typescript", "TypeScript"),
            ("python", "Python"),
            ("java", "Java"),
            ("csharp", "C#"),
            ("php", "PHP"),
            ("cpp", "C++"),
            ("rust", "Rust"),
            ("go", "Go"),
            ("swift", "Swift"),
        ] {
            select = select.item(
                SelectItem::new(value, value, label)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(6.))
                    .pl(px(10.))
                    .pr(px(10.))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::NORMAL)
                    .highlighted(move |style| style.bg(foreground).text_color(paper))
                    .child(
                        div().size(px(16.)).flex_none().child(
                            SelectItemIndicator::new()
                                .child(svg().data(CHECK.as_bytes()).size(px(16.))),
                        ),
                    )
                    .child(SelectItemText::new()),
            );
        }
        Field::new("language-field", select)
            .label(FieldLabel::new("Languages"))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(FontWeight::BOLD)
            .text_color(foreground)
    }
}
