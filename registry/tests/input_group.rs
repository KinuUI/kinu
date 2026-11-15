use super::*;

fn native_state() -> kinu_ui::InputGroupState {
    kinu_ui::InputGroupState {
        disabled: false,
        invalid: false,
        has_start: true,
        has_end: false,
        has_top: false,
        has_bottom: false,
        multiline: false,
    }
}
#[test]
fn neutral_focus_border_wins_over_invalid_and_sizes_follow_the_ladder() {
    for size in [
        crate::ui::utils::presentation::ControlSize::Default,
        crate::ui::utils::presentation::ControlSize::Compact,
    ] {
        let mut tokens = crate::verification::tokens();
        tokens.size = size;
        for scheme in [ThemeScheme::Light, ThemeScheme::Dark] {
            let colors = tokens.extras(scheme);
            let active = appearance(tokens.clone(), scheme, true, false, true);
            let active = (active.control)(native_state());
            assert_eq!(
                active.root.size.height,
                Some(px(size.metrics(&tokens).control_height).into())
            );
            assert_eq!(
                active.root.box_shadow.as_ref().unwrap()[0].color,
                colors.destructive.opacity(0.5)
            );
            let focused = appearance(tokens.clone(), scheme, true, true, true);
            let focused = (focused.control)(native_state());
            assert_eq!(
                focused.root.box_shadow.as_ref().unwrap()[0].color,
                colors.foreground.opacity(0.4)
            );
            assert_eq!(
                focused.root.padding.left,
                Some(px(size.metrics(&tokens).horizontal_padding).into())
            );
            assert!(focused.transition.is_some());
        }
    }
}

mod widget {
    use super::*;
    use gpui::{Context, Render, TestAppContext, VisualTestContext, point};

    struct Example {
        first: SharedString,
        second: SharedString,
        focus: FocusHandle,
        disabled: bool,
        read_only: bool,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            InputGroup::new("profile")
                .field(
                    InputField::new("first", "Name", self.first.clone())
                        .icon(IconName::Search)
                        .track_focus(&self.focus)
                        .disabled(self.disabled)
                        .read_only(self.read_only)
                        .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                            this.first = text.clone();
                            cx.notify();
                        })),
                )
                .field(
                    InputField::new("second", "Email", self.second.clone())
                        .icon(IconName::Mail)
                        .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                            this.second = text.clone();
                            cx.notify();
                        })),
                )
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }
    fn fixture(cx: &mut Context<Example>) -> Example {
        Example {
            first: "".into(),
            second: "".into(),
            focus: cx.focus_handle(),
            disabled: false,
            read_only: false,
        }
    }
    #[gpui::test]
    fn icon_padding_focuses_the_native_control_and_read_only_keeps_the_value(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, cx| fixture(cx));
        draw(cx);
        cx.simulate_click(point(px(20.), px(42.)), gpui::Modifiers::default());
        draw(cx);
        assert!(cx.update(|window, cx| view.read(cx).focus.is_focused(window)));
        cx.simulate_input("Ada");
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.first.clone()), "Ada");
        view.update(cx, |view, cx| {
            view.read_only = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_input("Ignored");
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.first.clone()), "Ada");
        view.update(cx, |view, cx| {
            view.read_only = false;
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_click(point(px(20.), px(42.)), gpui::Modifiers::default());
        draw(cx);
        cx.simulate_input("Ignored");
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.first.clone()), "Ada");
    }
    #[gpui::test]
    fn nearest_hover_across_the_gap_settles_without_idle_frame_requests(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (_, cx) = cx.add_window_view(|_, cx| fixture(cx));
        draw(cx);
        cx.simulate_mouse_move(point(px(30.), px(66.)), None, gpui::Modifiers::default());
        draw(cx);
        cx.executor().advance_clock(Duration::from_millis(81));
        draw(cx);
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        draw(cx);
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
    }
}
