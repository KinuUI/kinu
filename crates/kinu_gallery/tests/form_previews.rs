use gpui::{SharedString, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::form::VALIDATION_SOURCE;
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};
mod validation_example {
    include!("../src/previews/form/validation.rs");
    impl ValidatedForm {
        pub(super) fn values(&self) -> (SharedString, SharedString) {
            (self.name.clone(), self.age.clone())
        }
        pub(super) fn errors(&self) -> FormErrors {
            self.errors.clone()
        }
        pub(super) fn actions(&self) -> FormActions {
            self.actions.clone()
        }
    }
    #[test]
    fn profile_validation_preserves_the_declared_name_and_age_rules() {
        assert_eq!(
            validate_profile("", ""),
            vec![
                FormError::new("name", "Name is required"),
                FormError::new("age", "Age must be a positive number")
            ]
        );
        assert_eq!(
            validate_profile("Ada", "no"),
            vec![FormError::new("age", "Age must be a number")]
        );
        for age in ["0", "-1", "  "] {
            assert_eq!(
                validate_profile("Ada", age),
                vec![FormError::new("age", "Age must be a positive number")]
            );
        }
        for age in ["NaN", "inf", "-inf"] {
            assert_eq!(
                validate_profile("Ada", age),
                vec![FormError::new("age", "Age must be a number")]
            );
        }
        for age in ["1", "36", "0.5", "1e2"] {
            assert!(validate_profile("Ada", age).is_empty());
        }
    }
}
fn frame(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        draw(cx);
    }
}
fn controls(cx: &mut VisualTestContext) -> Vec<gpui::Quad> {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let mut controls = window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                quad.border_widths.top.0 == scale
                    && quad.bounds.size.width.0 == 256. * scale
                    && quad.bounds.size.height.0 == 32. * scale
            })
            .collect::<Vec<_>>();
        controls.sort_by(|a, b| a.bounds.origin.y.0.total_cmp(&b.bounds.origin.y.0));
        controls.dedup_by(|a, b| a.bounds == b.bounds);
        controls
    })
}
fn click_control(cx: &mut VisualTestContext, index: usize) {
    let center = controls(cx)[index].bounds.center();
    let scale = cx.update(|window, _| window.scale_factor());
    cx.simulate_click(
        point(px(center.x.0 / scale), px(center.y.0 / scale)),
        gpui::Modifiers::default(),
    );
    frame(cx);
}
fn has_error(cx: &mut VisualTestContext) -> bool {
    let error: gpui::Hsla = gpui::Oklcha::new(0.505, 0.213, 27.518, 1.).into();
    cx.update(|window, _| {
        window
            .painted_monochrome_sprites()
            .iter()
            .any(|glyph| glyph.color == error)
            || window
                .painted_subpixel_sprites()
                .iter()
                .any(|glyph| glyph.color == error)
    })
}
fn values(
    entity: &gpui::Entity<validation_example::ValidatedForm>,
    cx: &mut VisualTestContext,
) -> (SharedString, SharedString) {
    entity.read_with(cx, |example, _| example.values())
}
fn submit(entity: &gpui::Entity<validation_example::ValidatedForm>, cx: &mut VisualTestContext) {
    let actions = entity.read_with(cx, |example, _| example.actions());
    cx.update(|window, _| actions.submit(window));
    frame(cx);
}
#[test]
fn displayed_source_and_anatomy_compile_as_independent_files() {
    assert_eq!(
        VALIDATION_SOURCE,
        include_str!("../src/previews/form/validation.rs")
    );
    let _: fn() -> kinu_button_consumer::form_validation::ValidatedForm =
        kinu_button_consumer::form_validation::ValidatedForm::new;
    let _ = kinu_button_consumer::form_anatomy::anatomy();
    assert!(VALIDATION_SOURCE.contains("pub fn new() -> Self"));
    assert!(VALIDATION_SOURCE.contains("impl Render for"));
    for forbidden in [
        "crate::",
        "super::",
        "Gallery",
        "PageTheme",
        "PreviewTheme",
        "debug_selector",
        "track_focus",
        "demo_",
        "preview_",
        "Task<",
        "timer(",
    ] {
        assert!(
            !view::source_without_public_icon_import(VALIDATION_SOURCE).contains(forbidden),
            "Unexpected host dependency: {forbidden}"
        );
    }
}
#[gpui::test]
fn form_field_and_submit_geometry_and_colors_follow_both_color_schemes(cx: &mut TestAppContext) {
    let mut text_cx = view::text_context(cx);
    let cx = &mut text_cx;
    let (entity, cx) = host(cx, validation_example::ValidatedForm::new);
    frame(cx);
    for (scheme, ink, paper) in [
        (ColorScheme::Light, 0.145, 1.),
        (ColorScheme::Dark, 1., 0.145),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        frame(cx);
        let controls = controls(cx);
        assert_eq!(controls.len(), 3);
        let scale = cx.update(|window, _| window.scale_factor());
        let foreground: gpui::Hsla = gpui::Oklcha::new(ink, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(paper, 0., 0., 1.).into();
        for (control, y) in controls.iter().zip([24., 96., 144.]) {
            assert_eq!(control.bounds.origin.y.0, y * scale);
            assert_eq!(control.border_color, foreground);
            assert!(cx.update(|window, _| {
                window.painted_quads().iter().any(|quad| {
                    quad.bounds == control.bounds && quad.background.as_solid() == Some(background)
                })
            }));
        }
        assert_eq!(values(&entity, cx), ("".into(), "".into()));
    }
}
#[gpui::test]
fn invalid_submit_focuses_the_first_field_and_accepted_edits_clear_its_error(
    cx: &mut TestAppContext,
) {
    let mut text_cx = view::text_context(cx);
    let cx = &mut text_cx;
    let (entity, cx) = host(cx, validation_example::ValidatedForm::new);
    frame(cx);
    assert!(!has_error(cx));
    click_control(cx, 2);
    assert!(has_error(cx));
    cx.simulate_input("Ada");
    frame(cx);
    assert_eq!(
        values(&entity, cx),
        ("Ada".into(), "".into()),
        "The first invalid field must receive focus"
    );
    assert!(
        has_error(cx),
        "Age remains invalid after correcting the name"
    );
    cx.update(|window, cx| window.focus_next(cx));
    frame(cx);
    cx.simulate_input("36");
    frame(cx);
    assert_eq!(values(&entity, cx), ("Ada".into(), "36".into()));
    assert!(!has_error(cx));
    let before = entity.read_with(cx, |example, _| example.errors());
    submit(&entity, cx);
    let after = entity.read_with(cx, |example, _| example.errors());
    assert!(
        before != after,
        "The valid submission must produce a fresh response"
    );
    assert!(!has_error(cx));
}
#[gpui::test]
fn enter_submission_revalidates_the_age_and_theme_preserves_edits(cx: &mut TestAppContext) {
    let mut text_cx = view::text_context(cx);
    let cx = &mut text_cx;
    let (entity, cx) = host(cx, validation_example::ValidatedForm::new);
    frame(cx);
    click_control(cx, 0);
    cx.simulate_input("Ada");
    frame(cx);
    click_control(cx, 1);
    cx.simulate_input("0");
    frame(cx);
    cx.simulate_key_press("enter");
    frame(cx);
    assert!(has_error(cx));
    cx.simulate_input("36");
    frame(cx);
    assert_eq!(
        values(&entity, cx),
        ("Ada".into(), "36".into()),
        "Invalid age should be selected for replacement"
    );
    assert!(!has_error(cx));
    let focus = cx.update(|window, cx| window.focused(cx));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    frame(cx);
    assert_eq!(values(&entity, cx), ("Ada".into(), "36".into()));
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
    let before = entity.read_with(cx, |example, _| example.errors());
    cx.simulate_key_press("enter");
    frame(cx);
    let after = entity.read_with(cx, |example, _| example.errors());
    assert!(before != after);
}
