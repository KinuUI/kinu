use gpui::{
    BoxShadow, Context, FontWeight, Hsla, IntoElement, Oklcha, PathBuilder, Render, Window, canvas,
    point, prelude::*, px,
};
use kinu_ui::{
    ColorScheme, Popover, PopoverArrow, PopoverArrowState, PopoverDescription, PopoverPopup,
    PopoverPositioner, PopoverTitle, PopoverTrigger, PopupSide,
};

const TITLE: &str = "Notifications";
const DESCRIPTION: &str = "You are all caught up. Good job!";

pub struct NotificationsPopover {
    open: bool,
}
impl NotificationsPopover {
    pub fn new() -> Self {
        Self { open: false }
    }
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

impl Render for NotificationsPopover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(0.145, 0., 0., 1.).into();
        let white: Hsla = Oklcha::new(1., 0., 0., 1.).into();
        let foreground = if dark { white } else { ink };
        let paper = if dark { ink } else { white };
        let muted: Hsla = Oklcha::new(if dark { 0.708 } else { 0.439 }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        let trigger = PopoverTrigger::new("notifications-trigger")
            .accessibility_label(TITLE)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .h(px(32.))
            .px(px(12.))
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
            .child(TITLE);
        let mut popup = PopoverPopup::new("notifications-popup")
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
                PopoverArrow::new("notifications-arrow")
                    .w(px(12.))
                    .h(px(6.))
                    .child(arrow_shape(foreground, paper)),
            )
            .child(
                PopoverTitle::new("notifications-title")
                    .accessibility_label(TITLE)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .child(
                PopoverDescription::new("notifications-description")
                    .accessibility_label(DESCRIPTION)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(muted)
                    .child(DESCRIPTION),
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
        Popover::new("notifications", self.open)
            .flex()
            .justify_center()
            .trigger(trigger)
            .positioner(PopoverPositioner::new().side_offset(px(8.)))
            .popup(popup)
            .on_open_change(move |open, _, window, cx| change(&open, window, cx))
    }
}
