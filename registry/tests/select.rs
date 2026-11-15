use super::*;
use gpui::{Bounds, Pixels, div};

#[test]
fn decorative_projection_uses_native_rows_and_keeps_keyboard_and_pointer_targets_separate() {
    let mut facts = kinu_ui::SelectListPresentation {
        rows: vec![
            ("first", 0., true),
            ("disabled", 40., false),
            ("last", 80., true),
        ]
        .into_iter()
        .map(|(id, y, enabled)| kinu_ui::SelectRowPresentation {
            id: id.into(),
            bounds: Some(Bounds::new(
                gpui::point(px(0.), px(y)),
                gpui::size(px(160.), px(36.)),
            )),
            enabled,
            selected: false,
        })
        .collect::<Vec<_>>()
        .into(),
        selected_ids: std::rc::Rc::from([]),
        pointer_highlighted: None,
        pointer_position: Some(gpui::point(px(80.), px(70.))),
        decorative_active_id: None,
        keyboard_focused: Some("first".into()),
        keyboard_origin: false,
        list_bounds: None,
        viewport_bounds: Bounds::new(gpui::Point::default(), gpui::size(px(160.), px(120.))),
        open: true,
        open_session: 1,
    };
    assert_eq!(decorative_active(&facts), Some("last".into()));
    facts.keyboard_origin = true;
    assert_eq!(decorative_active(&facts), Some("first".into()));
    facts.keyboard_origin = false;
    facts.pointer_position = Some(gpui::point(px(180.), px(70.)));
    assert_eq!(decorative_active(&facts), None);
    facts.open = false;
    assert_eq!(decorative_active(&facts), None);
}

#[test]
fn named_tick_progress_respects_initial_selection_reversal_and_reopening() {
    let now = std::time::Instant::now();
    let mut facts = SelectIndicatorPresentation {
        selected: true,
        initially_selected: true,
        selection_revision: 0,
        open_session: 1,
    };
    let tokens = crate::verification::tokens();
    let easing = tokens.motion.curves;
    let draw = Duration::from_millis(tokens.motion.animations.check_draw.duration_ms);
    let retract = Duration::from_millis(tokens.motion.animations.check_retract.duration_ms);
    let mut tick = StrokeReveal::new(facts.open_session, facts.initially_selected, now, easing);
    assert_eq!(tick.sample(now), (1., true));
    facts.initially_selected = false;
    facts.selected = false;
    facts.open_session = 2;
    tick.update(
        facts.open_session,
        facts.selected,
        facts.initially_selected,
        now,
        draw,
        retract,
        easing,
    );
    assert_eq!(tick.sample(now), (0., true));
    facts.selected = true;
    facts.selection_revision = 1;
    tick.update(
        facts.open_session,
        facts.selected,
        facts.initially_selected,
        now,
        draw,
        retract,
        easing,
    );
    assert_eq!(tick.sample(now).0, 0.);
    let middle = now + Duration::from_millis(40);
    let before = tick.sample(middle).0;
    assert!(before > 0. && before < 1.);
    facts.selected = false;
    facts.selection_revision = 2;
    tick.update(
        facts.open_session,
        facts.selected,
        facts.initially_selected,
        middle,
        draw,
        retract,
        easing,
    );
    assert_eq!(tick.sample(middle).0, before);
    assert_eq!(tick.sample(middle + Duration::from_millis(40)), (0., true));
    facts.selected = true;
    facts.initially_selected = true;
    facts.open_session = 3;
    tick.update(
        facts.open_session,
        facts.selected,
        facts.initially_selected,
        middle + Duration::from_millis(100),
        draw,
        retract,
        easing,
    );
    assert_eq!(tick.sample(middle + Duration::from_millis(100)), (1., true));
}

#[test]
fn trigger_ladder_colors_and_focus_follow_the_explicit_select_style() {
    for (size, height, minimum, glyph) in [
        (ControlSize::Default, 36., 160., 16.),
        (ControlSize::Compact, 28., 128., 14.),
    ] {
        for scheme in [ThemeScheme::Light, ThemeScheme::Dark] {
            for variant in [SelectVariant::Bordered, SelectVariant::Borderless] {
                let mut tokens = crate::verification::tokens();
                tokens.size = size;
                let mut style = SelectStyle::new(tokens.clone());
                style.variant = variant;
                let palette = tokens.extras(scheme);
                let p = appearance(style, scheme);
                let state = kinu_ui::SelectTriggerState {
                    placeholder: true,
                    disabled: false,
                    invalid: false,
                    open: false,
                };
                let trigger = (p.trigger)(state);
                assert_eq!(trigger.base.size.height, Some(px(height).into()));
                assert_eq!(trigger.base.min_size.width, Some(px(minimum).into()));
                assert_eq!(trigger.base.text.color, Some(palette.muted_foreground.into()));
                assert_eq!(
                    trigger.base.border_color,
                    Some(if variant == SelectVariant::Bordered {
                        palette.border.into()
                    } else {
                        gpui::transparent_black()
                    })
                );
                assert_eq!(trigger.hover.background, Some(palette.hover().into()));
                assert_eq!(trigger.disabled.opacity, Some(0.5));
                assert_eq!(
                    trigger.focus.box_shadow.as_ref().unwrap()[0].color,
                    palette.brand.into()
                );
                assert_eq!(icon_size(size), glyph);
                let invalid = (p.trigger)(kinu_ui::SelectTriggerState {
                    invalid: true,
                    ..state
                });
                assert_eq!(
                    invalid.base.border_color,
                    Some(palette.destructive.opacity(0.5))
                );
            }
        }
    }
}

#[test]
fn popup_chrome_keeps_the_list_padding_fixed_rows_and_fast_motion() {
    let tokens = crate::verification::tokens();
    let p = appearance(SelectStyle::new(tokens.clone()), ThemeScheme::Dark);
    assert_eq!(p.popup.max_size.height, Some(px(300.).into()));
    assert_eq!(p.list.padding.top, Some(px(4.).into()));
    assert_eq!(p.list.padding.bottom, Some(px(4.).into()));
    assert_eq!(p.item.size.height, Some(px(36.).into()));
    assert_eq!(p.group_label.padding.top, Some(px(6.).into()));
    let motion = motion(tokens);
    assert_eq!(motion.enter.duration, Duration::from_millis(80));
    assert_eq!(motion.exit.duration, Duration::from_millis(60));
    assert_eq!(motion.initial_scale, 0.96);
    assert_eq!(motion.initial_opacity, 0.);
    assert_eq!(motion.enter_offset, px(4.));
}

mod widget {
    use super::*;
    use gpui::{Context, Entity, Modifiers, ParentElement, Render, TestAppContext, VisualTestContext};
    use kinu_ui::SelectItem;
    use std::{cell::Cell, rc::Rc};

    struct Example {
        value: Selection<usize>,
        open: bool,
        disabled: bool,
        trigger: Rc<Cell<Bounds<Pixels>>>,
    }
    impl Render for Example {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let open = cx.listener(|this, next: &bool, _, cx| {
                this.open = *next;
                cx.notify();
            });
            let change = cx.listener(|this, next: &Selection<usize>, _, cx| {
                this.value = next.clone();
                cx.notify();
            });
            let mut control = select(
                "choice",
                self.value.clone(),
                self.open,
                SelectStyle::new(crate::verification::tokens()),
                window,
                cx,
            )
            .disabled(self.disabled)
            .accessibility_label("Choice")
            .placeholder("Choose an option")
            .trigger_style(StyleRefinement::default().w(px(192.)))
            .on_open_change(move |next, _, window, cx| open(&next, window, cx))
            .on_value_change(move |next, _, window, cx| change(next, window, cx));
            for index in 0..16 {
                control = control.item(
                    SelectItem::new(index, index, format!("Option {}", index + 1))
                        .disabled(index == 1),
                );
            }
            let measured = self.trigger.clone();
            div()
                .w(px(320.))
                .on_children_prepainted(move |children, window, _| {
                    measured.set(window.element_to_window(children[0]))
                })
                .child(control)
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    fn setup(cx: &mut TestAppContext) -> (Entity<Example>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, _| Example {
            value: Selection::Single(None),
            open: false,
            disabled: false,
            trigger: Rc::new(Cell::new(Bounds::default())),
        });
        cx.update(|window, _| {
            window.activate_window();
            window.simulate_a11y_activation().unwrap();
        });
        draw(cx);
        (view, cx)
    }
    fn open(view: &Entity<Example>, cx: &mut VisualTestContext) {
        let position = view.read_with(cx, |view, _| {
            view.trigger.get().origin + gpui::point(px(96.), px(18.))
        });
        cx.simulate_click(position, Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.open));
    }
    #[gpui::test]
    fn keyboard_selection_in_a_long_list_acknowledges_then_closes_natively(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(cx);
        open(&view, cx);
        cx.simulate_keystrokes("end");
        draw(cx);
        cx.simulate_keystrokes("enter");
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.value.clone()),
            Selection::Single(Some(15))
        );
        assert!(view.read_with(cx, |view, _| view.open));
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.open));
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let json: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&tree).unwrap();
        let nodes = json["nodes"].as_object().unwrap();
        let trigger = nodes
            .values()
            .find(|node| node["aria"]["role"] == "ComboBox")
            .unwrap();
        assert_eq!(trigger["aria"]["label"], "Choice");
        assert_eq!(trigger["aria"]["expanded"], false);
    }
    #[gpui::test]
    fn disabled_rows_are_skipped_and_a_disabled_trigger_does_not_open(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = setup(cx);
        open(&view, cx);
        cx.simulate_keystrokes("home");
        draw(cx);
        cx.simulate_keystrokes("down");
        draw(cx);
        cx.simulate_keystrokes("enter");
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.value.clone()),
            Selection::Single(Some(2))
        );
        cx.simulate_keystrokes("escape");
        draw(cx);
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        let position = view.read_with(cx, |view, _| {
            view.trigger.get().origin + gpui::point(px(96.), px(18.))
        });
        cx.simulate_click(position, Modifiers::default());
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.open));
    }
}
