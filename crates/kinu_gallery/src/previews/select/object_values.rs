use gpui::{
    BoxShadow, Context, Edges, FontWeight, Hsla, IntoElement, Oklcha, Render, Window, div,
    prelude::*, px, svg,
};
use kinu_ui::{
    ColorScheme, Field, FieldLabel, Select, SelectIcon, SelectItem, SelectItemIndicator,
    SelectItemText, SelectList, SelectPopup, SelectPositioner, SelectScrollDownArrow,
    SelectScrollUpArrow, SelectTrigger, SelectValue, Selection,
};

const CARET: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M11 10H5l3 3.5zm0-4H5l3-3.5z"/></svg>"##;
const CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor"><path d="m2.5 8.5 4 4 7-9"/></svg>"##;
const UP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M12 10H4l4-4.5z"/></svg>"##;
const DOWN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M12 6H4l4 4.5z"/></svg>"##;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ShippingMethod {
    id: &'static str,
    name: &'static str,
    duration: &'static str,
    price: &'static str,
}

const SHIPPING_METHODS: [ShippingMethod; 3] = [
    ShippingMethod {
        id: "standard",
        name: "Standard",
        duration: "Delivers in 4-6 business days",
        price: "$4.99",
    },
    ShippingMethod {
        id: "express",
        name: "Express",
        duration: "Delivers in 2-3 business days",
        price: "$9.99",
    },
    ShippingMethod {
        id: "overnight",
        name: "Overnight",
        duration: "Delivers next business day",
        price: "$19.99",
    },
];

pub struct ObjectValueSelect {
    value: Selection<ShippingMethod>,
    open: bool,
}
impl ObjectValueSelect {
    pub fn new() -> Self {
        Self {
            value: Selection::Single(Some(SHIPPING_METHODS[0].clone())),
            open: false,
        }
    }
}

fn shipping_text(method: &ShippingMethod, secondary: Hsla) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(20.))
                .child(method.name),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(secondary)
                .child(format!("{} ({})", method.duration, method.price)),
        )
}

impl Render for ObjectValueSelect {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(0.145, 0., 0., 1.).into();
        let white: Hsla = Oklcha::new(1., 0., 0., 1.).into();
        let foreground = if dark { white } else { ink };
        let paper = if dark { ink } else { white };
        let secondary: Hsla = Oklcha::new(if dark { 0.708 } else { 0.439 }, 0., 0., 1.).into();
        let highlighted_secondary: Hsla =
            Oklcha::new(if dark { 0.439 } else { 0.708 }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        let value =
            SelectValue::new("").render_value::<ShippingMethod, _>(
                move |selection| match selection {
                    Selection::Single(Some(method)) => {
                        shipping_text(method, secondary).into_any_element()
                    }
                    Selection::Single(None) => gpui::Empty.into_any_element(),
                    Selection::Multiple(_) => panic!("Shipping method accepts a single selection"),
                },
            );
        let trigger = SelectTrigger::new("shipping-trigger")
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .min_w(px(256.))
            .min_h(px(32.))
            .py(px(6.))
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
            .child(value)
            .child(
                SelectIcon::new()
                    .size(px(16.))
                    .flex_none()
                    .child(svg().data(CARET.as_bytes()).size(px(16.))),
            );
        let mut popup = SelectPopup::new("shipping-popup")
            .min_anchor_width(px(28.))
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
        let value_change = cx.listener(|this, value: &Selection<ShippingMethod>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        let mut select = Select::new("shipping", self.value.clone(), self.open)
            .trigger(trigger)
            .positioner(SelectPositioner::new().side_offset(px(4.)))
            .popup(popup)
            .list(
                SelectList::new("shipping-list")
                    .py(px(4.))
                    .scroll_padding(Edges {
                        top: px(24.),
                        bottom: px(24.),
                        left: px(0.),
                        right: px(0.),
                    }),
            )
            .scroll_up_arrow(
                SelectScrollUpArrow::new("shipping-scroll-up")
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .w_full()
                    .h(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(paper)
                    .text_color(foreground)
                    .text_size(px(12.))
                    .child(svg().data(UP.as_bytes()).size(px(16.))),
            )
            .scroll_down_arrow(
                SelectScrollDownArrow::new("shipping-scroll-down")
                    .absolute()
                    .bottom(px(0.))
                    .left(px(0.))
                    .w_full()
                    .h(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(paper)
                    .text_color(foreground)
                    .text_size(px(12.))
                    .child(svg().data(DOWN.as_bytes()).size(px(16.))),
            )
            .on_open_change(move |open, _, window, cx| open_change(&open, window, cx))
            .on_value_change(move |value, _, window, cx| value_change(value, window, cx));
        for method in SHIPPING_METHODS {
            let label = format!("{} {} ({})", method.name, method.duration, method.price);
            select = select.item(
                SelectItem::new(method.id, method.clone(), label)
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .py(px(6.))
                    .pl(px(10.))
                    .pr(px(16.))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::NORMAL)
                    .highlighted(move |style| style.bg(foreground).text_color(paper))
                    .child(
                        div()
                            .relative()
                            .top(px(5.6))
                            .size(px(16.))
                            .flex_none()
                            .child(
                                SelectItemIndicator::new()
                                    .child(svg().data(CHECK.as_bytes()).size(px(16.))),
                            ),
                    )
                    .child_with_state(move |state| {
                        SelectItemText::new().child(shipping_text(
                            &method,
                            if state.highlighted {
                                highlighted_secondary
                            } else {
                                secondary
                            },
                        ))
                    }),
            );
        }
        Field::new("shipping-field", select)
            .label(FieldLabel::new("Shipping method"))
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
