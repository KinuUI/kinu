use gpui::{
    Bounds, Context, IntoElement, MouseButton, ParentElement, Pixels, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, prelude::*, px,
};
use crate::ui::components::card::{Card, CardButton};
use std::{cell::Cell, rc::Rc};

struct DisabledCard {
    disabled: bool,
    clicks: [Rc<Cell<usize>>; 3],
    bounds: [Rc<Cell<Bounds<Pixels>>>; 3],
}

impl Render for DisabledCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let native_clicks = self.clicks[0].clone();
        let styled_clicks = self.clicks[1].clone();
        let custom_clicks = self.clicks[2].clone();
        let controls = [
            kinu_ui::Button::new("native-footer")
                .accessibility_label("Native footer")
                .w_full()
                .h_full()
                .on_click(move |_, _, _| native_clicks.set(native_clicks.get() + 1))
                .child("Native footer")
                .into_any_element(),
            CardButton::new("styled-footer", "Styled footer")
                .w_full()
                .h_full()
                .on_click(move |_, _, _| styled_clicks.set(styled_clicks.get() + 1))
                .into_any_element(),
            div()
                .id("custom-footer")
                .w_full()
                .h_full()
                .on_click(move |_, _, _| custom_clicks.set(custom_clicks.get() + 1))
                .child("Custom footer")
                .into_any_element(),
        ];
        let footer =
            div()
                .flex()
                .flex_col()
                .children(
                    controls
                        .into_iter()
                        .zip(self.bounds.iter())
                        .map(|(control, bounds)| {
                            let bounds = bounds.clone();
                            div()
                                .w(px(140.))
                                .h(px(28.))
                                .on_prepainted(move |rect, _, _| bounds.set(rect))
                                .child(control)
                        }),
                );
        div().p(px(40.)).w(px(420.)).child(
            Card::new("disabled-card", "Card")
                .disabled(self.disabled)
                .footer(footer),
        )
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn disabled_card_blocks_native_styled_and_custom_footer_pointer_activation(
    cx: &mut TestAppContext,
) {
    cx.update(crate::verification::install_theme);
    let (view, cx) = cx.add_window_view(|_, _| DisabledCard {
        disabled: false,
        clicks: std::array::from_fn(|_| Rc::new(Cell::new(0))),
        bounds: std::array::from_fn(|_| Rc::new(Cell::new(Bounds::default()))),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    for (disabled, expected) in [(false, 1), (true, 1), (false, 2)] {
        view.update(cx, |state, cx| {
            state.disabled = disabled;
            cx.notify();
        });
        draw(cx);
        let bounds = view.read_with(cx, |state, _| {
            state.bounds.each_ref().map(|bounds| bounds.get())
        });
        for bounds in bounds {
            assert!(bounds.size.width > px(0.) && bounds.size.height > px(0.));
            cx.simulate_mouse_down(bounds.center(), MouseButton::Left, Default::default());
            cx.simulate_mouse_up(bounds.center(), MouseButton::Left, Default::default());
            draw(cx);
        }
        assert_eq!(
            view.read_with(cx, |state, _| state
                .clicks
                .each_ref()
                .map(|count| count.get())),
            [expected; 3]
        );
    }
}

struct FocusCard {
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Render for FocusCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.bounds.clone();
        div().p(px(40.)).w(px(420.)).child(
            div()
                .on_prepainted(move |rect, _, _| bounds.set(rect))
                .child(
                    crate::ui::components::card::CardGroup::new("focus-group")
                        .card(Card::new("focus-card", "Focusable card").on_click(|_, _| {})),
                ),
        )
    }
}

#[gpui::test]
fn card_keyboard_focus_paints_an_outer_ring_without_changing_layout(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    let (view, cx) = cx.add_window_view(|_, _| FocusCard {
        bounds: Rc::new(Cell::new(Bounds::default())),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let before = view.read_with(cx, |state, _| state.bounds.get());
    assert!(cx.update(|window, _| window.painted_shadows().is_empty()));
    cx.simulate_keystrokes("tab");
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert_eq!(view.read_with(cx, |state, _| state.bounds.get()), before);
    cx.update(|window, _| {
        let shadows = window.painted_shadows();
        assert_eq!(shadows.len(), 1);
        let shadow = shadows[0];
        assert_eq!(shadow.blur_radius, px(0.).scale(window.scale_factor()));
        assert_eq!(shadow.bounds, before.dilate(px(1.)).scale(window.scale_factor()));
    });
}
