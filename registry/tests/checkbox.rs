use super::*;
use gpui::{Context, MouseButton, Render, TestAppContext};
use kinu_ui::{Field, FieldLabel};

#[test]
fn check_draws_through_the_reference_vertices_and_keeps_enter_exit_timings() {
    assert_eq!(check_vertices(0.), vec![point(px(6.), px(12.)); 2]);
    let elbow = check_vertices(1. / 3.);
    assert!((f32::from(elbow.last().unwrap().x) - 10.).abs() < 0.0001);
    assert!((f32::from(elbow.last().unwrap().y) - 16.).abs() < 0.0001);
    assert_eq!(
        check_vertices(1.),
        vec![
            point(px(6.), px(12.)),
            point(px(10.), px(16.)),
            point(px(18.), px(8.))
        ]
    );
    let timing = crate::verification::tokens().motion.animations;
    assert_eq!(
        Duration::from_millis(timing.check_draw.duration_ms),
        Duration::from_millis(80)
    );
    assert_eq!(
        Duration::from_millis(timing.check_retract.duration_ms),
        Duration::from_millis(40)
    );
}

#[test]
fn initial_checked_marks_start_complete_and_retargets_start_at_the_current_path() {
    let mut state = Presentation::new(CheckState::Checked);
    assert_eq!(state.progress.get(), 1.);
    state.progress.set(0.4);
    state.update(CheckState::Unchecked);
    assert_eq!(state.from, 0.4);
    assert_eq!(state.revision, 1);
    state.update(CheckState::Unchecked);
    assert_eq!(state.revision, 1);
}

struct Fixture {
    value: CheckState,
    disabled: bool,
    requests: usize,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let control = Checkbox::new("choice", self.value)
            .disabled(self.disabled)
            .on_change(cx.listener(|this, value: &CheckState, _, cx| {
                this.value = *value;
                this.requests += 1;
                cx.notify();
            }));
        Field::new("choice-field", control)
            .label(FieldLabel::new("Notifications"))
            .flex()
            .flex_row_reverse()
            .items_center()
    }
}
#[gpui::test]
fn label_and_keyboard_share_native_activation_and_disabled_blocks_changes(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        value: CheckState::Unchecked,
        disabled: false,
        requests: 0,
    });
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
    });
    let center = cx.update(|window, _| {
        let scale = window.scale_factor();
        let quad = window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                (quad.bounds.size.width.0 - 16. * scale).abs() < 0.01
                    && (quad.border_widths.top.0 - 1.5 * scale).abs() < 0.01
            })
            .expect("Checkbox border");
        point(
            px(quad.bounds.center().x.0 / scale),
            px(quad.bounds.center().y.0 / scale),
        )
    });
    cx.simulate_click(center, gpui::Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        view.read_with(cx, |this, _| this.value),
        CheckState::Checked
    );
    cx.simulate_key_press("space");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        view.read_with(cx, |this, _| this.value),
        CheckState::Unchecked
    );
    cx.simulate_click(center + point(px(40.), px(0.)), gpui::Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        view.read_with(cx, |this, _| this.value),
        CheckState::Checked
    );
    view.update(cx, |this, cx| {
        this.disabled = true;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_down(center, MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_up(center, MouseButton::Left, gpui::Modifiers::default());
    assert_eq!(view.read_with(cx, |this, _| this.requests), 3);
}

struct ShapeFixture {
    tokens: ComponentTheme,
}
impl Render for ShapeFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(80.))
            .h(px(80.))
            .child(Checkbox::new("shape-choice", CheckState::Unchecked).tokens(self.tokens.clone()))
    }
}

#[gpui::test]
fn standalone_checkbox_sizes_and_shapes_keep_reference_corner_geometry(cx: &mut TestAppContext) {
    use crate::ui::utils::presentation::Shape;
    cx.update(crate::verification::install_theme);
    let (view, cx) = cx.add_window_view(|_, _| ShapeFixture {
        tokens: crate::verification::tokens(),
    });
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        for (size, square, rounded_radius) in
            [(ControlSize::Default, 16., 5.), (ControlSize::Compact, 14., 4.)]
        {
            for shape in [Shape::Rounded, Shape::Pill, Shape::Sharp] {
                view.update(cx, |view, cx| {
                    view.tokens.size = size;
                    view.tokens.shape = shape;
                    cx.notify();
                });
                crate::verification::draw(cx);
                cx.update(|window, _| {
                    let scale = window.scale_factor();
                    let quad = window
                        .painted_quads()
                        .into_iter()
                        .find(|quad| {
                            quad.bounds.size.width.0 == square * scale
                                && quad.bounds.size.height.0 == square * scale
                                && quad.border_widths.top.0 == 1.5 * scale
                        })
                        .expect("Standalone checkbox border");
                    let radius = if shape == Shape::Sharp {
                        0.
                    } else {
                        rounded_radius
                    } * scale;
                    assert_eq!(quad.corner_radii.top_left.0, radius);
                    assert_eq!(quad.corner_radii.top_right.0, radius);
                    assert_eq!(quad.corner_radii.bottom_left.0, radius);
                    assert_eq!(quad.corner_radii.bottom_right.0, radius);
                });
            }
        }
    }
}
