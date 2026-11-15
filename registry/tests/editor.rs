use crate::ui::editor::Editor;
use gpui::{
    AppContext as _, Bounds, Context, Entity, Focusable as _, IntoElement, Pixels,
    Render, TestAppContext, VisualTestContext, Window, div, prelude::*, px,
};
use kinu_ui::EditorState;
use std::{cell::Cell, rc::Rc};

struct EditorExample {
    state: Entity<EditorState>,
    frame: Rc<Cell<Bounds<Pixels>>>,
}

impl Render for EditorExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let frame = self.frame.clone();
        div().w(px(360.)).h(px(300.))
            .on_children_prepainted(move |children, window, _| {
                frame.set(window.element_to_window(children[0]));
            })
            .child(Editor::new(&self.state).w(px(320.)).h(px(136.)))
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn copied_editor_retains_the_application_document_and_blocks_readonly_and_disabled_input(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        crate::theme::install(cx).expect("Installed consumer theme and fonts");
        cx.set_reduce_motion(true);
    });
    let (view, cx) = cx.add_window_view(|window, cx| EditorExample {
        state: cx.new(|cx| {
            let mut state = EditorState::new("", window, cx);
            state.set_accessibility_label("Source editor", cx);
            state
        }),
        frame: Rc::new(Cell::new(Bounds::default())),
    });
    let state = view.read_with(cx, |view, _| view.state.clone());
    cx.update(|window, cx| {
        let focus = state.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    draw(cx);
    let frame = view.read_with(cx, |view, _| view.frame.get());
    assert_eq!(frame.size.width, px(320.));
    assert_eq!(frame.size.height, px(136.), "Caller height must refine the themed 240px default");

    cx.simulate_input("First");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("Second");
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "First\nSecond");
    let revision = state.read_with(cx, |state, _| state.revision());
    state.update_in(cx, |state, window, cx| state.set_read_only(true, window, cx));
    draw(cx);
    cx.simulate_input("Ignored");
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "First\nSecond");
    assert_eq!(state.read_with(cx, |state, _| state.revision()), revision);

    state.update_in(cx, |state, window, cx| {
        state.set_read_only(false, window, cx);
        state.set_disabled(true, window, cx);
    });
    draw(cx);
    cx.simulate_input("Blocked");
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "First\nSecond");
    assert_eq!(state.read_with(cx, |state, _| state.revision()), revision);
}
