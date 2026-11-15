pub use kinu_gallery_theme as theme;
pub use kinu_gallery_components::ui;
mod horizontal_example {
use crate::theme::Theme;
use crate::ui::utils::scroll_fade::scroll_fade;
use gpui::{Axis, Context, Render, Window, div, px, prelude::*};
use kinu_ui::{ScrollArea, ScrollAreaAxes, ScrollAreaViewport};

pub struct HorizontalScrollFadePreview {
    pub handle: gpui::ScrollHandle,
    pub state: std::rc::Rc<std::cell::Cell<Option<kinu_ui::ScrollAreaState>>>,
}
impl HorizontalScrollFadePreview {
    pub fn new() -> Self {
        Self { handle: gpui::ScrollHandle::new(), state: std::rc::Rc::new(std::cell::Cell::new(None)) }
    }
}
impl Render for HorizontalScrollFadePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let rows = (1..=12).map(|index| {
                div().flex_none().flex().items_center().w(px(112.)).h(px(64.)).px_3()
                    .rounded_lg().bg(theme.muted)
                    .child(format!("Item {index}"))
            });
        let viewport = ScrollAreaViewport::new().flex().gap_2().p(px(6.))
            .axes(ScrollAreaAxes::Horizontal)
            .accessibility_label("Items")
            .scroll_fade(scroll_fade(Axis::Horizontal))
            .children(rows);
        let state = self.state.clone();
        ScrollArea::new("utility-scroll-fade-horizontal", viewport)
            .track_scroll(&self.handle)
            .on_state_change(move |value, _, _| state.set(Some(*value)))
            .w_full().h(px(100.))
            .border_1().border_color(theme.border).rounded_xl()
            .font_family(theme.font_sans).text_size(px(14.)).line_height(px(20.))
            .text_color(theme.foreground)
    }
}

}

fn horizontal_probe_frame(cx: &mut gpui::VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
}
fn assert_horizontal_probe(
    cx: &mut gpui::VisualTestContext,
    handle: gpui::ScrollHandle,
    state: std::rc::Rc<std::cell::Cell<Option<kinu_ui::ScrollAreaState>>>,
) {
    use gpui::{Modifiers, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, point, px};
    horizontal_probe_frame(cx);
    let initial = state.get().expect("Initial native ScrollArea state");
    assert!(initial.has_overflow_x, "Twelve fixed112px items must overflow the480px viewport: {initial:?}");
    assert!(!initial.has_overflow_y, "Horizontal example must fit vertically: {initial:?}");
    assert!(initial.max_position.x > px(160.));
    assert_eq!(initial.position.x, px(0.));
    assert!(!initial.overflow_x_start && initial.overflow_x_end);
    let viewport = handle.bounds();
    for (source, touch_phase) in [
        (ScrollSource::DiscretePointer, TouchPhase::Ended),
        (ScrollSource::Pointer, TouchPhase::Started),
    ] {
        let before = state.get().unwrap();
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(-80.), px(0.))),
            modifiers: Modifiers::default(),
            touch_phase,
            source,
        });
        horizontal_probe_frame(cx);
        let after = state.get().unwrap();
        assert!(after.position.x > before.position.x, "Horizontal pixel input must move this viewport: {source:?}");
        assert_eq!(after.max_position, initial.max_position);
        assert_eq!(handle.bounds(), viewport);
        assert!(handle.offset().x < px(0.));
        assert_eq!(handle.offset().y, px(0.));
        assert!(after.overflow_x_start && after.overflow_x_end);
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(0.))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Ended,
            source,
        });
        horizontal_probe_frame(cx);
    }
}

#[gpui::test]
fn horizontal_utility_direct_rows_have_overflow_and_accept_x_input(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| { crate::theme::install(cx).unwrap(); cx.set_reduce_motion(true); });
    let example = horizontal_example::HorizontalScrollFadePreview::new();
    let handle = example.handle.clone();
    let state = example.state.clone();
    let (_, cx) = cx.add_window_view(move |_, _| example);
    cx.simulate_resize(gpui::size(gpui::px(480.), gpui::px(180.)));
    cx.update(|window, _| window.activate_window());
    assert_horizontal_probe(cx, handle, state);
}
