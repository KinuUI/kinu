use super::*;

#[test]
fn multiline_dimensions_use_three_to_ten_lines_and_merged_pill_radius() {
    for (size, minimum, maximum, padding) in [
        (ControlSize::Default, 76., 216., 7.),
        (ControlSize::Compact, 64., 190., 4.),
    ] {
        for shape in [Shape::Rounded, Shape::Pill, Shape::Sharp] {
            let mut tokens = crate::verification::tokens();
            tokens.size = size;
            tokens.shape = shape;
            let appearance = multiline_appearance(
                tokens.clone(),
                TextInputAppearance {
                    style: StyleRefinement::default().h(px(36.)),
                    placeholder_color: None,
                    resize: None,
                    transition: None,
                },
            );
            assert_eq!(appearance.style.size.height, Some(gpui::Length::Auto));
            assert_eq!(appearance.style.min_size.height, Some(px(minimum).into()));
            assert_eq!(appearance.style.max_size.height, Some(px(maximum).into()));
            assert_eq!(appearance.style.padding.top, Some(px(padding).into()));
            assert_eq!(appearance.style.padding.bottom, Some(px(padding).into()));
            assert_eq!(appearance.resize, Some(kinu_ui::InputResize::None));
            let radius = if shape == Shape::Pill {
                shape.radii(&tokens).merged
            } else {
                shape.radii(&tokens).item
            };
            assert_eq!(
                appearance.style.corner_radii.top_left,
                Some(px(radius).into())
            );
        }
    }
}

mod widget {
    use super::*;
    use gpui::{Context, Render, TestAppContext, div, prelude::*};

    struct Example {
        value: SharedString,
        focus: FocusHandle,
        read_only: bool,
        disabled: bool,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(320.)).child(
                Textarea::new("message", self.value.clone())
                    .track_focus(&self.focus)
                    .read_only(self.read_only)
                    .disabled(self.disabled)
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.value = value.clone();
                        cx.notify();
                    })),
            )
        }
    }

    fn draw(cx: &mut gpui::VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn multiline_editing_and_read_only_are_owned_by_native_input(cx: &mut TestAppContext) {
        cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, cx| Example {
            value: "".into(),
            focus: cx.focus_handle(),
            read_only: false,
            disabled: false,
        });
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        draw(cx);
        cx.simulate_input("First");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("Second");
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.value.clone()),
            "First\nSecond"
        );
        view.update(cx, |view, cx| {
            view.read_only = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_input("Ignored");
        assert_eq!(
            view.read_with(cx, |view, _| view.value.clone()),
            "First\nSecond"
        );
    }
}

mod layout_regressions {
    use super::*;
    use gpui::{
        Bounds, Context, Entity, Modifiers, PlatformWindow as _, Render, ScrollDelta, ScrollEvent,
        ScrollSource, TestAppContext, TouchPhase, VisualTestContext, div, point, prelude::*, px,
    };
    use std::{cell::Cell, rc::Rc};

    struct LayoutExample {
        value: SharedString,
        width: f32,
        tokens: ComponentTheme,
        focus: FocusHandle,
        bounds: Rc<Cell<Bounds<gpui::Pixels>>>,
    }
    impl Render for LayoutExample {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let bounds = self.bounds.clone();
            div()
                .id("outer-document")
                .w(px(self.width))
                .h(px(400.))
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .on_children_prepainted(move |children, window, _| {
                            bounds.set(window.element_to_window(children[0]));
                        })
                        .child(
                            Textarea::new("measured-message", self.value.clone())
                                .tokens(self.tokens.clone())
                                .track_focus(&self.focus)
                                .on_change(cx.listener(|state, text: &SharedString, _, cx| {
                                    state.value = text.clone();
                                    cx.notify();
                                })),
                        ),
                )
                .child(div().h(px(800.)).flex_none())
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    fn setup(
        size: ControlSize,
        text: SharedString,
        cx: &mut TestAppContext,
    ) -> (Entity<LayoutExample>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut tokens = crate::verification::tokens();
            tokens.size = size;
            LayoutExample {
                value: text,
                width: 600.,
                tokens,
                focus: cx.focus_handle(),
                bounds: Rc::new(Cell::new(Bounds::default())),
            }
        });
        draw(cx);
        (view, cx)
    }
    fn frame(view: &Entity<LayoutExample>, cx: &VisualTestContext) -> Bounds<gpui::Pixels> {
        view.read_with(cx, |state, _| state.bounds.get())
    }
    fn native<R>(
        cx: &mut VisualTestContext,
        inspect: impl FnOnce(&mut gpui::PlatformInputHandler) -> R,
    ) -> R {
        let handle = cx.update(|window, _| window.window_handle());
        let mut window = cx.cx.test_window(handle);
        let mut handler = window
            .take_input_handler()
            .expect("focused textarea owns native input");
        let result = inspect(&mut handler);
        window.set_input_handler(handler);
        result
    }

    #[gpui::test]
    fn real_layout_grows_caps_shrinks_and_rewraps_in_both_sizes(cx: &mut TestAppContext) {
        cx.update(crate::verification::install_theme);
        for (size, minimum, maximum, line_height) in [
            (ControlSize::Default, 76., 216., 20.),
            (ControlSize::Compact, 64., 190., 18.),
        ] {
            let (view, cx) = setup(size, "".into(), cx);
            assert_eq!(frame(&view, cx).size.height, px(minimum));
            view.update(cx, |state, cx| {
                state.value = "row\nrow\nrow\nrow\nrow".into();
                cx.notify();
            });
            draw(cx);
            assert_eq!(frame(&view, cx).size.height, px(minimum + 2. * line_height));
            view.update(cx, |state, cx| {
                state.value = vec!["row"; 20].join("\n").into();
                cx.notify();
            });
            draw(cx);
            assert_eq!(frame(&view, cx).size.height, px(maximum));
            view.update(cx, |state, cx| {
                state.value = "short".into();
                cx.notify();
            });
            draw(cx);
            assert_eq!(frame(&view, cx).size.height, px(minimum));
            view.update(cx, |state, cx| {
                state.value = "word ".repeat(16).into();
                cx.notify();
            });
            draw(cx);
            let wide = frame(&view, cx);
            view.update(cx, |state, cx| {
                state.width = 120.;
                cx.notify();
            });
            draw(cx);
            let narrow = frame(&view, cx);
            assert_eq!(narrow.size.width, px(120.));
            assert!(
                narrow.size.height > wide.size.height,
                "narrow text must wrap into more rows"
            );
            assert!(narrow.size.height <= px(maximum));
        }
    }

    #[gpui::test]
    fn capped_text_scrolls_internally_and_caret_follows_without_moving_frame(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::verification::install_theme);
        let text: SharedString = vec!["row"; 20].join("\n").into();
        let end = text.encode_utf16().count();
        let (view, cx) = setup(ControlSize::Default, text, cx);
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        draw(cx);
        let outer = frame(&view, cx);
        let first = native(cx, |handler| handler.bounds_for_range(0..0).unwrap());
        cx.simulate_event(ScrollEvent {
            position: outer.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(-60.))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        draw(cx);
        assert_eq!(
            frame(&view, cx),
            outer,
            "the parent document must not consume an internal scroll"
        );
        let scrolled = native(cx, |handler| handler.bounds_for_range(0..0).unwrap());
        assert!(
            scrolled.top() < first.top(),
            "the text geometry must move inside the fixed frame"
        );
        native(cx, |handler| handler.set_selected_text_range(end..end));
        draw(cx);
        let caret = native(cx, |handler| handler.bounds_for_range(end..end).unwrap());
        assert!(caret.top() >= outer.top());
        assert!(caret.bottom() <= outer.bottom());
        assert_eq!(
            frame(&view, cx),
            outer,
            "caret reveal must not resize or move the outer frame"
        );
    }

    struct LabeledExample;
    impl Render for LabeledExample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            kinu_ui::Field::new("feedback-field", Textarea::new("feedback-text", "Hi"))
                .label(kinu_ui::FieldLabel::new("Feedback"))
                .description(kinu_ui::FieldDescription::new("It grows with your text."))
                .w(px(384.))
        }
    }
    #[gpui::test]
    fn field_label_is_related_to_the_native_multiline_control(cx: &mut TestAppContext) {
        cx.update(crate::verification::install_theme);
        let (_, cx) = cx.add_window_view(|_, _| LabeledExample);
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let json: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&tree).unwrap();
        let nodes = json["nodes"].as_object().unwrap();
        let control = nodes
            .values()
            .find(|node| node["aria"]["role"] == "MultilineTextInput")
            .unwrap();
        assert_eq!(control["aria"]["value"], "Hi");
        let labels = control["aria"]["labelled_by"]
            .as_array()
            .expect("Field registers an explicit native label relationship");
        assert_eq!(labels.len(), 1);
        let label = nodes
            .values()
            .find(|node| node["accesskit_id"] == labels[0])
            .expect("The control's label ID must resolve to a live AX node");
        assert_eq!(label["aria"]["role"], "Label");
        assert_eq!(label["aria"]["value"], "Feedback");
        assert_eq!(control["aria"]["description"], "It grows with your text.");
    }
}
