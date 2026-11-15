#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Context, Modifiers, Render, TestAppContext, VisualTestContext};
    use std::cell::Cell;
    struct Probe {
        value: SliderValue,
        scale: SliderScale,
        disabled: bool,
        read_only: bool,
        fieldset_disabled: bool,
        field_disabled: bool,
        compact: bool,
        factor: f32,
        hide_value: bool,
        changes: usize,
        bounds: Rc<Cell<Bounds<Pixels>>>,
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut slider = Slider::new("probe", self.value.clone(), self.scale.clone())
                .disabled(self.disabled)
                .read_only(self.read_only)
                .on_change(cx.listener(|this, next: &SliderChange, _, cx| {
                    this.value = next.value.clone();
                    this.changes += 1;
                    cx.notify();
                }));
            if self.hide_value {
                slider = slider.show_value(false);
            }
            if self.compact {
                slider = slider.compact();
            }
            let bounds = self.bounds.clone();
            let content = div()
                .scale(self.factor)
                .w(px(288.))
                .on_children_prepainted(move |children, window, _| {
                    bounds.set(window.element_to_window(children[0]))
                })
                .child(kinu_ui::Field::new("field", slider).disabled(self.field_disabled));
            kinu_ui::Fieldset::new("fieldset")
                .disabled(self.fieldset_disabled)
                .child(content)
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    fn setup(
        cx: &mut TestAppContext,
        value: SliderValue,
        scale: SliderScale,
    ) -> (Entity<Probe>, &mut VisualTestContext) {
        cx.update(|cx| crate::ui::utils::presentation::install_fonts(cx).unwrap());
        let (view, cx) =
            cx.add_window_view(|_, _| probe(value, scale, Rc::new(Cell::new(Bounds::default()))));
        cx.update(|window, _| window.activate_window());
        draw(cx);
        (view, cx)
    }
    fn key(cx: &mut VisualTestContext, text: &str) {
        cx.simulate_keystrokes(text);
        draw(cx);
    }
    fn probe(value: SliderValue, scale: SliderScale, bounds: Rc<Cell<Bounds<Pixels>>>) -> Probe {
        Probe {
            value,
            scale,
            disabled: false,
            read_only: false,
            fieldset_disabled: false,
            field_disabled: false,
            compact: true,
            factor: 1.,
            hide_value: false,
            changes: 0,
            bounds,
        }
    }
    struct CachedSibling(Rc<Cell<usize>>);
    impl Render for CachedSibling {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            div().w(px(288.)).h(px(40.))
        }
    }
    struct NotificationScope {
        slider: Entity<Probe>,
        sibling: Entity<CachedSibling>,
    }
    impl Render for NotificationScope {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .child(
                    self.slider
                        .clone()
                        .cached(StyleRefinement::default().w(px(288.)).h(px(96.))),
                )
                .child(
                    self.sibling
                        .clone()
                        .cached(StyleRefinement::default().w(px(288.)).h(px(40.))),
                )
        }
    }
    #[gpui::test]
    fn hover_does_not_invalidate_an_unrelated_cached_view(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        cx.update(|cx| crate::ui::utils::presentation::install_fonts(cx).unwrap());
        let renders = Rc::new(Cell::new(0));
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let (root, cx) = cx.add_window_view(|_, cx| NotificationScope {
            slider: cx.new(|_| {
                probe(
                    SliderValue::Single(50.),
                    SliderScale::new(0., 100., 1., 10.),
                    bounds.clone(),
                )
            }),
            sibling: cx.new(|_| CachedSibling(renders.clone())),
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        let initial = renders.get();
        assert!(initial > 0);
        cx.simulate_mouse_move(
            bounds.get().origin + point(px(220.), px(18.)),
            None,
            Modifiers::default(),
        );
        draw(cx);
        assert_eq!(renders.get(), initial);
        drop(root);
    }
    #[gpui::test]
    fn hover_motion_settles_on_the_executor_clock(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(
            cx,
            SliderValue::Single(50.),
            SliderScale::new(0., 100., 1., 10.),
        );
        let bounds = view.read_with(cx, |view, _| view.bounds.get());
        cx.simulate_mouse_move(
            bounds.origin + point(px(220.), px(18.)),
            None,
            Modifiers::default(),
        );
        draw(cx);
        assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) > 0);
        for _ in 0..100 {
            cx.executor().advance_clock(Duration::from_millis(20));
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
            });
            draw(cx);
        }
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
    }
    #[gpui::test]
    fn pointer_and_keys_delegate_to_native_discrete_values(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(
            cx,
            SliderValue::Single(0.7),
            SliderScale::discrete([0.1, 0.5, 0.7, 1.1, 1.3]),
        );
        let bounds = view.read_with(cx, |v, _| v.bounds.get());
        cx.simulate_click(
            bounds.top_right() - point(px(12.), px(-18.)),
            Modifiers::default(),
        );
        draw(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(1.3)
        );
        key(cx, "left");
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(1.1)
        );
        key(cx, "home");
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(0.1)
        );
    }
    #[gpui::test]
    fn readonly_disabled_and_fieldset_disabled_are_inert(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(
            cx,
            SliderValue::Single(25.),
            SliderScale::new(0., 100., 1., 10.),
        );
        for mode in 0..4 {
            view.update(cx, |v, cx| {
                v.read_only = mode == 0;
                v.disabled = mode == 1;
                v.fieldset_disabled = mode == 2;
                v.field_disabled = mode == 3;
                cx.notify();
            });
            draw(cx);
            let bounds = view.read_with(cx, |v, _| v.bounds.get());
            cx.simulate_click(
                bounds.top_right() - point(px(12.), px(-18.)),
                Modifiers::default(),
            );
            draw(cx);
            key(cx, "right");
            assert_eq!(
                view.read_with(cx, |v, _| v.value.clone()),
                SliderValue::Single(25.)
            );
        }
    }
    #[gpui::test]
    fn clicking_value_edits_enter_once_escape_cancels_and_restores_thumb_focus(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(
            cx,
            SliderValue::Single(25.),
            SliderScale::new(0., 100., 1., 10.),
        );
        let bounds = view.read_with(cx, |v, _| v.bounds.get());
        cx.simulate_click(bounds.origin + point(px(6.), px(18.)), Modifiers::default());
        draw(cx);
        cx.simulate_input("42");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(42.)
        );
        assert_eq!(view.read_with(cx, |v, _| v.changes), 1);
        cx.simulate_click(bounds.origin + point(px(6.), px(18.)), Modifiers::default());
        draw(cx);
        cx.simulate_input("73");
        key(cx, "escape");
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(42.)
        );
        key(cx, "right");
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(43.)
        );
    }
    #[gpui::test]
    fn discrete_ax_publishes_actual_values_and_neighbor_actions_without_a_fake_fixed_step(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(
            cx,
            SliderValue::Single(0.7),
            SliderScale::discrete([0.1, 0.5, 0.7, 1.1, 1.3]),
        );
        cx.update(|w, _| {
            w.simulate_a11y_activation().unwrap();
        });
        draw(cx);
        let tree = cx.update(|w, _| w.debug_a11y_tree_json().unwrap());
        let json: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&tree).unwrap();
        let node = json["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|n| n["aria"]["role"] == "Slider")
            .unwrap();
        assert_eq!(node["aria"]["numeric_value"], 0.7);
        assert_eq!(node["aria"]["min_numeric_value"], 0.1);
        assert_eq!(node["aria"]["max_numeric_value"], 1.3);
        assert!(node["aria"]["numeric_value_step"].is_null());
        let id = node["accesskit_id"].as_str().unwrap().parse().unwrap();
        cx.update(|w, cx| {
            w.simulate_a11y_action(
                gpui::accesskit::ActionRequest {
                    action: gpui::accesskit::Action::Increment,
                    target_tree: gpui::accesskit::TreeId::ROOT,
                    target_node: gpui::accesskit::NodeId(id),
                    data: None,
                },
                cx,
            )
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(1.1)
        );
    }
    #[gpui::test]
    fn range_ax_exposes_two_slider_names_values_and_readonly(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(
            cx,
            SliderValue::Range(vec![25., 75.]),
            SliderScale::new(0., 100., 1., 10.),
        );
        view.update(cx, |v, cx| {
            v.read_only = true;
            cx.notify();
        });
        draw(cx);
        cx.update(|w, _| {
            w.simulate_a11y_activation().unwrap();
        });
        draw(cx);
        let tree = cx.update(|w, _| w.debug_a11y_tree_json().unwrap());
        let json: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&tree).unwrap();
        let nodes: Vec<_> = json["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter(|n| n["aria"]["role"] == "Slider")
            .collect();
        assert_eq!(nodes.len(), 2, "{tree}");
        assert!(nodes.iter().any(|n| n["aria"]["label"] == "Minimum"));
        assert!(nodes.iter().any(|n| n["aria"]["label"] == "Maximum"));
        assert!(nodes.iter().any(|n| n["aria"]["numeric_value"] == 25.));
        assert!(nodes.iter().any(|n| n["aria"]["numeric_value"] == 75.));
        let id = nodes[0]["accesskit_id"].as_str().unwrap().parse().unwrap();
        cx.update(|w, cx| {
            w.simulate_a11y_action(
                gpui::accesskit::ActionRequest {
                    action: gpui::accesskit::Action::Increment,
                    target_tree: gpui::accesskit::TreeId::ROOT,
                    target_node: gpui::accesskit::NodeId(id),
                    data: None,
                },
                cx,
            )
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Range(vec![25., 75.])
        );
    }
    #[gpui::test]
    fn blur_commits_one_edit_without_an_enter_duplicate(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(
            cx,
            SliderValue::Single(25.),
            SliderScale::new(0., 100., 1., 10.),
        );
        let bounds = view.read_with(cx, |v, _| v.bounds.get());
        cx.simulate_click(bounds.origin + point(px(6.), px(18.)), Modifiers::default());
        draw(cx);
        cx.simulate_input("64");
        cx.update(|w, cx| {
            w.blur(cx);
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(64.)
        );
        assert_eq!(view.read_with(cx, |v, _| v.changes), 1);
        cx.update(|w, cx| {
            assert!(
                w.focused(cx).is_none(),
                "blur commit must not reclaim the next control's focus"
            )
        });
        draw(cx);
        assert_eq!(view.read_with(cx, |v, _| v.changes), 1);
    }
    #[gpui::test]
    fn unfinished_edit_blurs_without_changing_value_or_trapping_focus(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(
            cx,
            SliderValue::Single(25.),
            SliderScale::new(0., 100., 1., 10.),
        );
        let bounds = view.read_with(cx, |v, _| v.bounds.get());
        cx.simulate_click(bounds.origin + point(px(6.), px(18.)), Modifiers::default());
        draw(cx);
        cx.simulate_input("-");
        cx.update(|w, cx| w.blur(cx));
        draw(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.value.clone()),
            SliderValue::Single(25.)
        );
        assert_eq!(view.read_with(cx, |v, _| v.changes), 0);
        cx.update(|w, cx| assert!(w.focused(cx).is_none()));
        cx.simulate_click(bounds.origin + point(px(6.), px(18.)), Modifiers::default());
        draw(cx);
        cx.simulate_input("64");
        draw(cx);
        key(cx, if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" });
        cx.simulate_input("-");
        cx.update(|w, cx| w.blur(cx));
        draw(cx);
        assert_eq!(view.read_with(cx, |v, _| v.value.clone()), SliderValue::Single(25.));
        assert_eq!(view.read_with(cx, |v, _| v.changes), 0);
        cx.update(|w, cx| assert!(w.focused(cx).is_none()));
    }
    #[gpui::test]
    fn range_pointer_gap_and_capture_follow_ancestor_scale(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        for factor in [1., 1.5] {
            let (view, cx) = setup(
                cx,
                SliderValue::Range(vec![25., 75.]),
                SliderScale::new(0., 100., 1., 10.),
            );
            view.update(cx, |v, cx| {
                v.factor = factor;
                v.hide_value = true;
                cx.notify();
            });
            draw(cx);
            let bounds = view.read_with(cx, |v, _| v.bounds.get());
            let start = bounds.origin + point(px((10. + 268. * 0.25) * factor), px(18. * factor));
            cx.simulate_mouse_down(start, gpui::MouseButton::Left, Modifiers::default());
            draw(cx);
            let end = bounds.origin + point(px((10. + 268.) * factor), px(18. * factor));
            cx.simulate_mouse_move(end, Some(gpui::MouseButton::Left), Modifiers::default());
            draw(cx);
            cx.simulate_mouse_up(end, gpui::MouseButton::Left, Modifiers::default());
            draw(cx);
            let values = view.read_with(cx, |v, _| v.value.values().to_vec());
            assert_eq!(values[1], 75.);
            assert!(
                (values[1] - values[0]) * 268. / 100. >= 10. - 0.01,
                "factor={factor}, values={values:?}"
            );
            assert!(values[0] > 65.);
        }
    }
    #[derive(Clone, PartialEq, gpui::Action)]
    #[action(no_json, no_register)]
    struct ParentEscape;
    struct NumericEscapeProbe {
        focus: FocusHandle,
        value: Option<f64>,
        escapes: usize,
    }
    impl Render for NumericEscapeProbe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .key_context("NumericEscapeParent")
                .on_action(cx.listener(|this, _: &ParentEscape, _, cx| {
                    this.escapes += 1;
                    cx.notify();
                }))
                .child(
                    NumberField::new("native-number", self.value)
                        .track_focus(&self.focus)
                        .on_change(cx.listener(
                            |this, event: &kinu_ui::NumberFieldChange, _, cx| {
                                this.value = event.value;
                                cx.notify();
                            },
                        )),
                )
        }
    }
    #[gpui::test]
    fn number_field_without_cancel_hook_preserves_parent_escape(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        cx.update(|cx| {
            cx.bind_keys([gpui::KeyBinding::new(
                "escape",
                ParentEscape,
                Some("NumericEscapeParent"),
            )])
        });
        let (view, cx) = cx.add_window_view(|_, cx| NumericEscapeProbe {
            focus: cx.focus_handle(),
            value: Some(25.),
            escapes: 0,
        });
        cx.update(|w, cx| {
            w.activate_window();
            view.read(cx).focus.clone().focus(w, cx);
        });
        draw(cx);
        key(cx, "escape");
        assert_eq!(view.read_with(cx, |v, _| v.escapes), 1);
    }
    #[test]
    fn scrubber_direct_motion_uses_the_drawn_eight_pixel_grip() {
        for x in [136., 140., 144.] {
            assert!(on_scrubber_grip(x, 144., 0.));
        }
        for x in [135.9, 144.1] {
            assert!(!on_scrubber_grip(x, 144., 0.));
        }
        for x in [9., 13., 17.] {
            assert!(on_scrubber_grip(x, 0., 17.));
        }
        assert!(!on_scrubber_grip(8.9, 0., 17.));
    }
    #[test]
    fn geometry_and_motion_use_reference_constants_without_owning_values() {
        let scale = SliderScale::discrete([1.3, 0.1, 0.7, 0.5, 1.1, 0.7]);
        assert_eq!(scale.step_values().unwrap(), &[0.1, 0.5, 0.7, 1.1, 1.3]);
        assert_eq!(scale.snap(0.3), 0.1);
        assert!((scale.fraction(0.7) - 0.5).abs() < 0.0001);
        let mut state = SpringState {
            position: 25.,
            velocity: 0.,
        };
        let config = crate::verification::tokens().motion.moderate.spring;
        assert!(spring(&mut state, 75., config, 0.01, false));
        assert!(state.position > 25. && state.position < 75.);
        assert!(!spring(&mut state, 75., config, 0.01, true));
        assert_eq!(state.position, 75.);
    }
}
