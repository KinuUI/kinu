use gpui::{
    BoxShadow, Context, FocusHandle, FontWeight, Hsla, IntoElement, Oklcha, PathBuilder, Render,
    Window, canvas, div, point, prelude::*, px,
};
use kinu_ui::{
    Button, ColorScheme, Popover, PopoverArrow, PopoverArrowState, PopoverClose,
    PopoverDescription, PopoverFocusTarget, PopoverPopup, PopoverPositioner, PopoverTitle,
    PopoverTrigger, PopupSide,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Daily,
    Weekly,
}
impl Delivery {
    fn label(self) -> &'static str {
        match self {
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
        }
    }
}

pub struct NotificationSchedulePopover {
    open: bool,
    delivery: Delivery,
    daily_focus: FocusHandle,
    weekly_focus: FocusHandle,
}
impl NotificationSchedulePopover {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            delivery: Delivery::Daily,
            daily_focus: cx.focus_handle(),
            weekly_focus: cx.focus_handle(),
        }
    }
}

fn control_style<E: Styled>(element: E, foreground: Hsla, paper: Hsla) -> E {
    element
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .h(px(32.))
        .px(px(12.))
        .border_1()
        .border_color(foreground)
        .rounded_none()
        .bg(paper)
        .text_color(foreground)
        .text_size(px(14.))
        .line_height(gpui::relative(1.))
        .font_weight(FontWeight::NORMAL)
        .whitespace_nowrap()
}

fn arrow_shape(ink: Hsla, paper: Hsla) -> gpui::Canvas<()> {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let side = PopoverArrowState::current(window).side;
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            if width <= 0. || height <= 0. {
                return;
            }
            for (inset, color) in [(0., ink), (1., paper)] {
                let vertices = match side {
                    PopupSide::Bottom | PopupSide::Top => {
                        let half = width / 2.;
                        let diagonal = half.hypot(height);
                        let x = inset * diagonal / height;
                        let y = inset * diagonal / half;
                        let points = [(x, height), (half, y), (width - x, height)];
                        points.map(|(x, y)| {
                            if side == PopupSide::Top {
                                (x, height - y)
                            } else {
                                (x, y)
                            }
                        })
                    }
                    PopupSide::Left | PopupSide::Right => {
                        let half = height / 2.;
                        let diagonal = width.hypot(half);
                        let x = inset * diagonal / half;
                        let y = inset * diagonal / width;
                        let points = [(width, y), (x, half), (width, height - y)];
                        points.map(|(x, y)| {
                            if side == PopupSide::Left {
                                (width - x, y)
                            } else {
                                (x, y)
                            }
                        })
                    }
                };
                let mut path = PathBuilder::fill();
                path.move_to(bounds.origin + point(px(vertices[0].0), px(vertices[0].1)));
                path.line_to(bounds.origin + point(px(vertices[1].0), px(vertices[1].1)));
                path.line_to(bounds.origin + point(px(vertices[2].0), px(vertices[2].1)));
                path.close();
                window.paint_path(path.build().expect("Closed popover arrow triangle"), color);
            }
        },
    )
    .size_full()
}

impl Render for NotificationSchedulePopover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(0.145, 0., 0., 1.).into();
        let white: Hsla = Oklcha::new(1., 0., 0., 1.).into();
        let foreground = if dark { white } else { ink };
        let paper = if dark { ink } else { white };
        let muted: Hsla = Oklcha::new(if dark { 0.708 } else { 0.439 }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        let label = format!("{} notifications", self.delivery.label());
        let trigger = control_style(
            PopoverTrigger::new("schedule-trigger").accessibility_label(label.clone()),
            foreground,
            paper,
        )
        .bg(if self.open { hover } else { paper })
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(active))
        .focus_visible(move |style| {
            style
                .outline_width(px(2.))
                .outline_offset(px(-1.))
                .outline_color(foreground)
        })
        .child(label);
        let options = [Delivery::Daily, Delivery::Weekly]
            .into_iter()
            .map(|delivery| {
                control_style(
                    Button::new(delivery.label())
                        .track_focus(match delivery {
                            Delivery::Daily => &self.daily_focus,
                            Delivery::Weekly => &self.weekly_focus,
                        })
                        .accessibility_label(delivery.label()),
                    foreground,
                    paper,
                )
                .hover(move |style| style.bg(hover))
                .active(move |style| style.bg(active))
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(foreground)
                })
                .child(delivery.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.delivery = delivery;
                    this.open = false;
                    cx.notify();
                }))
            });
        let close = control_style(
            PopoverClose::new("schedule-close").accessibility_label("Close"),
            foreground,
            paper,
        )
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(active))
        .focus_visible(move |style| {
            style
                .outline_width(px(2.))
                .outline_offset(px(-1.))
                .outline_color(foreground)
        })
        .child("Close");
        let title = "Notification frequency";
        let description = "Choose how often to receive updates.";
        let mut popup = PopoverPopup::new("schedule-popup")
            .initial_focus(PopoverFocusTarget::Handle(match self.delivery {
                Delivery::Daily => self.daily_focus.clone(),
                Delivery::Weekly => self.weekly_focus.clone(),
            }))
            .relative()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(12.))
            .max_w(px(500.))
            .border_1()
            .border_color(foreground)
            .rounded_none()
            .bg(paper)
            .text_color(foreground)
            .child(
                PopoverArrow::new("schedule-arrow")
                    .w(px(12.))
                    .h(px(6.))
                    .child(arrow_shape(foreground, paper)),
            )
            .child(
                PopoverTitle::new("schedule-title")
                    .accessibility_label(title)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                PopoverDescription::new("schedule-description")
                    .accessibility_label(description)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(muted)
                    .child(description),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .flex_wrap()
                    .justify_center()
                    .children(options)
                    .child(close),
            );
        if !dark {
            popup = popup.shadow(vec![BoxShadow::new(
                px(4.),
                px(4.),
                gpui::hsla(0., 0., 0., 0.12),
            )]);
        }
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        Popover::new("notification-schedule", self.open)
            .flex()
            .justify_center()
            .trigger(trigger)
            .positioner(PopoverPositioner::new().side_offset(px(8.)))
            .popup(popup)
            .on_open_change(move |open, _, window, cx| change(&open, window, cx))
    }
}
