use super::*;

#[test]
fn field_type_scale_and_gap_ladder_are_explicit() {
    for size in [
        crate::ui::utils::presentation::ControlSize::Default,
        crate::ui::utils::presentation::ControlSize::Compact,
    ] {
        let mut tokens = crate::verification::tokens();
        tokens.size = size;
        for role in [
            TextRole::Body,
            TextRole::Caption,
            TextRole::Subtitle,
        ] {
            let style = typography(tokens.clone(), role);
            assert_eq!(
                style.text.font_size,
                Some(px(role.metrics(size, &tokens).size).into())
            );
            assert_eq!(
                style.text.line_height,
                Some(px(role.metrics(size, &tokens).line_height).into())
            );
        }
        let mut group = field_group_with_tokens(tokens.clone());
        assert_eq!(group.style().gap.height, Some(px(12.).into()));
    }
}

mod widget {
    use super::*;
    use gpui::{
        Context, IntoElement, Modifiers, Render, TestAppContext,
        VisualTestContext, point,
    };
    use kinu_ui::CheckState;

    #[gpui::test]
    fn standalone_errors_expose_the_same_unique_messages_to_accessibility(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        struct Errors;
        impl Render for Errors {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div().children(field_errors_with_tokens(
                    "requirements",
                    &["First".into(), "".into(), "First".into(), "Second".into()],
                    crate::verification::tokens(),
                    window,
                    cx,
                ))
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Errors);
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let json: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&tree).unwrap();
        let alert = json["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["role"] == "Alert")
            .expect("error alert");
        assert_eq!(alert["aria"]["value"], "First\nSecond");
    }

    struct Choice {
        value: CheckState,
        changes: usize,
        disabled: bool,
    }
    impl Render for Choice {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let tokens = crate::verification::tokens();
            let control = Checkbox::new("choice", self.value).on_change(cx.listener(
                |this, value: &CheckState, _, cx| {
                    this.value = *value;
                    this.changes += 1;
                    cx.notify();
                },
            ));
            choice_card_with_tokens("choice-field", control, tokens.clone(), window, cx)
                .disabled(self.disabled)
                .label(field_label_with_tokens(
                    "Workspace",
                    FieldLayout::LeadingControl,
                    tokens.clone(),
                    window,
                    cx,
                ))
                .description(field_description_with_tokens(
                    "Receive workspace updates.",
                    tokens.clone(),
                    window,
                    cx,
                ))
                .w(px(320.))
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    #[gpui::test]
    fn card_padding_activates_the_native_control_once_and_respects_disabled(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, _| Choice {
            value: CheckState::Unchecked,
            changes: 0,
            disabled: false,
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        cx.simulate_click(point(px(4.), px(4.)), Modifiers::default());
        draw(cx);
        view.read_with(cx, |view, _| {
            assert_eq!(view.value, CheckState::Checked);
            assert_eq!(view.changes, 1);
        });
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_click(point(px(4.), px(4.)), Modifiers::default());
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.changes), 1);
    }

    #[gpui::test]
    fn descriptions_and_error_content_stay_bound_after_a_custom_layout(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        struct Example;
        impl Render for Example {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let tokens = crate::verification::tokens();
                field_with_tokens(
                    "email-field",
                    crate::ui::components::input::Input::new("email", ""),
                    FieldLayout::Vertical,
                    tokens.clone(),
                    window,
                    cx,
                )
                .label(field_label_with_tokens(
                    "Email",
                    FieldLayout::Vertical,
                    tokens.clone(),
                    window,
                    cx,
                ))
                .description(field_description_with_tokens("Work email only.", tokens.clone(), window, cx))
                .error(
                    field_error_with_tokens(FieldErrorMatch::Always, tokens.clone(), window, cx)
                        .message("Enter your email."),
                )
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Example);
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let json: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&tree).unwrap();
        let nodes = json["nodes"].as_object().unwrap();
        let input = nodes
            .values()
            .find(|node| node["aria"]["role"] == "TextInput")
            .expect("native input");
        assert!(
            input["aria"]["labelled_by"]
                .as_array()
                .is_some_and(|labels| !labels.is_empty())
        );
        assert_eq!(
            input["aria"]["description"],
            "Work email only. Enter your email."
        );
    }
}
