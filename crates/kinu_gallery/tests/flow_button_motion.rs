pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

use gpui::{
    AppContext, Context, Entity, IntoElement, Render, ScrollHandle, StyleRefinement,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use kinu_gallery::ui::components::{button::Button, tokens::install_fonts};
use std::{cell::Cell, rc::Rc, time::Duration};

struct LoadingCard {
    renders: Rc<Cell<usize>>,
}
impl Render for LoadingCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        Button::new("loading").label("Loading").loading(true)
    }
}
struct StaticCard(Rc<Cell<usize>>);
impl Render for StaticCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.set(self.0.get() + 1);
        div().w_full().h_full().child("Static sibling")
    }
}
struct MotionHost {
    loading_renders: Rc<Cell<usize>>,
    sibling: Entity<StaticCard>,
    scroll: ScrollHandle,
    renders: Rc<Cell<usize>>,
}
impl Render for MotionHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let loading = window.use_keyed_state("loading-preview", cx, |_, _| LoadingCard {
            renders: self.loading_renders.clone(),
        });
        div()
            .id("viewport")
            .w(px(400.))
            .h(px(160.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(loading.cached(StyleRefinement::default().w(px(360.)).h(px(80.))))
                    .child(
                        self.sibling
                            .clone()
                            .cached(StyleRefinement::default().w(px(360.)).h(px(80.))),
                    )
                    .child(div().h(px(800.)).flex_none()),
            )
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

#[derive(Debug, PartialEq)]
struct FrameSample {
    callbacks: usize,
    loading_renders: usize,
    host_renders: usize,
    sibling_renders: usize,
}
fn sample_frame(
    cx: &mut VisualTestContext,
    loading: &Cell<usize>,
    host: &Cell<usize>,
    sibling: &Cell<usize>,
) -> FrameSample {
    let before = (loading.get(), host.get(), sibling.get());
    cx.executor().advance_clock(Duration::from_micros(16_667));
    let callbacks = cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
    FrameSample {
        callbacks,
        loading_renders: loading.get() - before.0,
        host_renders: host.get() - before.1,
        sibling_renders: sibling.get() - before.2,
    }
}

#[gpui::test]
fn loading_frame_demand_stays_bounded_after_long_display_and_scroll_reentry(
    cx: &mut TestAppContext,
) {
    cx.update(crate::verification::install_theme);
    cx.update(|cx| install_fonts(cx).expect("Flow fonts must load"));
    let loading = Rc::new(Cell::new(0));
    let host = Rc::new(Cell::new(0));
    let sibling = Rc::new(Cell::new(0));
    let scroll = ScrollHandle::new();
    let (view, cx) = cx.add_window_view(|_, cx| MotionHost {
        loading_renders: loading.clone(),
        sibling: cx.new(|_| StaticCard(sibling.clone())),
        scroll: scroll.clone(),
        renders: host.clone(),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    for _ in 0..30 {
        sample_frame(cx, &loading, &host, &sibling);
    }
    let baseline = sample_frame(cx, &loading, &host, &sibling);
    assert!(
        baseline.callbacks > 0 && baseline.loading_renders > 0,
        "spinner must actually advance: {baseline:?}"
    );
    assert_eq!(
        baseline.sibling_renders, 0,
        "spinner must preserve cached siblings: {baseline:?}"
    );
    for frame in 0..1_200 {
        let sample = sample_frame(cx, &loading, &host, &sibling);
        assert_eq!(
            sample, baseline,
            "frame demand changed after {frame} frames"
        );
    }
    cx.executor().advance_clock(Duration::from_secs(3_600));
    assert_eq!(
        sample_frame(cx, &loading, &host, &sibling),
        baseline,
        "elapsed time must not accumulate frame callbacks"
    );
    scroll.set_offset(point(px(0.), px(-400.)));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    for _ in 0..60 {
        sample_frame(cx, &loading, &host, &sibling);
    }
    scroll.set_offset(point(px(0.), px(0.)));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    for _ in 0..30 {
        sample_frame(cx, &loading, &host, &sibling);
    }
    assert_eq!(
        sample_frame(cx, &loading, &host, &sibling),
        baseline,
        "scroll reentry must not multiply loading callbacks"
    );
    eprintln!(
        "Flow loading stable-frame sample: {baseline:?}; 1200 frames, one-hour age, scroll exit/reentry"
    );
}

struct IconSlotAlignmentHost {
    trailing: bool,
    icon_extent: f32,
}
impl Render for IconSlotAlignmentHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use kinu_gallery::ui::components::button::ButtonSize;
        let extent = self.icon_extent;
        let icon = move |_| div().flex_none().size(px(extent)).debug_selector(|| "custom-icon".into()).into_any_element();
        let button = Button::new("icon-owner").accessibility_label("Icon action").size(ButtonSize::IconCompact);
        let button = if self.trailing { button.trailing_icon(icon) } else { button.leading_icon(icon) };
        div().p(px(20.)).child(button.into_primitive(window, cx))
    }
}
#[gpui::test]
fn custom_icon_slots_remain_centered_when_the_child_has_an_explicit_size(cx: &mut TestAppContext) {
    cx.update(verification::install_theme);
    cx.update(|cx| { install_fonts(cx).expect("Flow fonts"); cx.set_reduce_motion(true); });
    for trailing in [false, true] {
        for icon_extent in [10., 14., 16., 20.] {
            let (_, visual) = cx.add_window_view(|_, _| IconSlotAlignmentHost { trailing, icon_extent });
            visual.update(|window, _| { window.activate_window(); window.simulate_a11y_activation().expect("Button AX"); });
            draw(visual);
            let button = visual.update(|window, _| {
                let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("AX tree")).unwrap();
                let node = tree["nodes"].as_object().unwrap().values().find(|node| node["aria"]["label"] == "Icon action").expect("Button node");
                let id = gpui::accesskit::NodeId(node["accesskit_id"].as_str().unwrap().parse().unwrap());
                let bounds = window.debug_a11y_node(id).unwrap().bounds().expect("Button bounds");
                let scale = f64::from(window.scale_factor());
                point(px(((bounds.x0 + bounds.x1) / (2. * scale)) as f32), px(((bounds.y0 + bounds.y1) / (2. * scale)) as f32))
            });
            let icon = visual.debug_bounds("custom-icon").expect("Custom icon geometry");
            assert!((button.x - icon.center().x).abs() < px(0.01)
                && (button.y - icon.center().y).abs() < px(0.01),
                "Explicit custom icon must remain centered: trailing={trailing}, extent={icon_extent}, button={button:?}, icon={icon:?}");
        }
    }
}

struct DestructiveColorHost {
    active: bool,
}
impl Render for DestructiveColorHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("destructive-color")
            .label("Delete")
            .variant(kinu_gallery::ui::components::button::ButtonVariant::Destructive)
            .active(self.active)
    }
}

#[gpui::test]
fn destructive_rest_and_forced_active_use_the_distinct_reference_washes(cx: &mut TestAppContext) {
    cx.update(verification::install_theme);
    for (scheme, rest_alpha, active_alpha) in [(kinu_ui::ColorScheme::Light, 0.15, 0.25), (kinu_ui::ColorScheme::Dark, 0.20, 0.30)] {
        cx.update(|cx| kinu_ui::ColorScheme::set_override(Some(scheme), cx));
        for (active, alpha) in [(false, rest_alpha), (true, active_alpha)] {
            let (_, visual) = cx.add_window_view(|_, _| DestructiveColorHost { active });
            draw(visual);
            let expected = match scheme {
                kinu_ui::ColorScheme::Light => gpui::Hsla::from(verification::tokens().light_theme.destructive_fill),
                kinu_ui::ColorScheme::Dark => gpui::Hsla::from(verification::tokens().dark_theme.destructive_fill),
            }.opacity(alpha).to_rgb();
            let fills = visual.update(|window, _| window.painted_quads().into_iter().filter_map(|quad| quad.background.as_solid()).collect::<Vec<_>>());
            assert!(fills.iter().any(|fill| {
                let actual = fill.to_rgb();
                [(actual.r, expected.r), (actual.g, expected.g), (actual.b, expected.b), (actual.a, expected.a)].into_iter().all(|(a, b)| (a - b).abs() < 0.00001)
            }), "Destructive must use reference alpha {alpha}; scheme={scheme:?}, active={active}, painted={fills:?}");
        }
    }
}
