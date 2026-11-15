use super::*;

mod numeric_widget {
    use super::*;
    use std::time::Duration;
    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext, div, point};

    struct Example {
        value: Option<f64>,
        tokens: ComponentTheme,
        disabled: bool,
        read_only: bool,
        fieldset_disabled: bool,
        focus: FocusHandle,
        after: FocusHandle,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(360.))
                .p(px(20.))
                .flex()
                .flex_col()
                .child(
                    kinu_ui::Fieldset::new("settings")
                        .disabled(self.fieldset_disabled)
                        .child(
                            NumberInput::new("seats", self.value)
                                .tokens(self.tokens.clone())
                                .min(1.)
                                .max(5.)
                                .placeholder("Seats")
                                .accessibility_label("Seats")
                                .track_focus(&self.focus)
                                .disabled(self.disabled)
                                .read_only(self.read_only)
                                .w(px(320.))
                                .on_change(cx.listener(
                                    |this, change: &NumberFieldChange, _, cx| {
                                        this.value = change.value;
                                        cx.notify();
                                    },
                                )),
                        ),
                )
                .child(
                    kinu_ui::Button::new("after")
                        .track_focus(&self.after)
                        .child("After"),
                )
        }
    }
    fn example(size: crate::ui::utils::presentation::ControlSize, cx: &mut Context<Example>) -> Example {
        let mut tokens = crate::verification::tokens();
        tokens.size = size;
        Example {
            value: Some(2.),
            tokens,
            disabled: false,
            read_only: false,
            fieldset_disabled: false,
            focus: cx.focus_handle(),
            after: cx.focus_handle(),
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn right_overlaid_steppers_and_keyboard_use_the_native_control_in_both_sizes(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        for size in [
            crate::ui::utils::presentation::ControlSize::Default,
            crate::ui::utils::presentation::ControlSize::Compact,
        ] {
            let (view, cx) = cx.add_window_view(|_, cx| example(size, cx));
            draw(cx);
            let layout = number_layout(size);
            let y = px(20. + size.metrics(&crate::verification::tokens()).control_height / 2.);
            let increment = point(px(340. - layout.inset - layout.button_size / 2.), y);
            let decrement = point(px(340. - layout.inset - 1.5 * layout.button_size), y);
            cx.simulate_click(increment, Modifiers::default());
            draw(cx);
            assert_eq!(view.read_with(cx, |view, _| view.value), Some(3.));
            cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
            cx.simulate_click(decrement, Modifiers::default());
            draw(cx);
            assert_eq!(view.read_with(cx, |view, _| view.value), Some(2.));
            cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
            cx.simulate_keystrokes("up");
            draw(cx);
            assert_eq!(view.read_with(cx, |view, _| view.value), Some(3.));
            cx.update(|window, cx| {
                window.focus_next(cx);
            });
            draw(cx);
            cx.update(|window, cx| {
                assert!(
                    view.read(cx).after.is_focused(window),
                    "numeric steppers must not add tab stops"
                )
            });
            view.update(cx, |view, cx| {
                view.read_only = true;
                cx.notify();
            });
            draw(cx);
            cx.simulate_click(increment, Modifiers::default());
            draw(cx);
            assert_eq!(view.read_with(cx, |view, _| view.value), Some(3.));
            view.update(cx, |view, cx| {
                view.read_only = false;
                view.disabled = true;
                cx.notify();
            });
            draw(cx);
            cx.simulate_click(increment, Modifiers::default());
            draw(cx);
            assert_eq!(view.read_with(cx, |view, _| view.value), Some(3.));
            view.update(cx, |view, cx| {
                view.disabled = false;
                view.fieldset_disabled = true;
                cx.notify();
            });
            draw(cx);
            cx.simulate_click(decrement, Modifiers::default());
            draw(cx);
            assert_eq!(view.read_with(cx, |view, _| view.value), Some(3.));
        }
    }

    #[gpui::test]
    fn numeric_color_motion_stops_requesting_frames_after_settling(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (_, cx) =
            cx.add_window_view(|_, cx| example(crate::ui::utils::presentation::ControlSize::Default, cx));
        draw(cx);
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
        cx.simulate_mouse_move(point(px(60.), px(38.)), None, Modifiers::default());
        draw(cx);
        assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) > 0);
        cx.executor().advance_clock(Duration::from_millis(81));
        draw(cx);
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        draw(cx);
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
    }
}
