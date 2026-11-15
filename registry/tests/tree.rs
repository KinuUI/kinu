use crate::ui::tree::Tree;
use gpui::{AppContext as _, Context, Entity, Focusable as _, IntoElement, Render, TestAppContext, VisualTestContext, Window, div, prelude::*, px};
use kinu_ui::{TreeItem, TreeState};
use std::{cell::Cell, rc::Rc};
struct Files { state: Entity<TreeState>, icons: Rc<Cell<usize>> }
impl Render for Files {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let icons = self.icons.clone();
        Tree::new(&self.state).accessibility_label("Copied tree").w(px(300.)).h(px(140.))
            .icon(move |_, _, _| {
                icons.set(icons.get() + 1);
                div().size(px(16.)).child("X").into_any_element()
            })
    }
}
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}
#[gpui::test]
fn copied_tree_uses_custom_elements_and_virtualized_native_selection(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::install(cx).expect("Consumer theme and fonts"));
    let (view, cx) = cx.add_window_view(|_, cx| Files {
        state: cx.new(|cx| {
            let mut state = TreeState::new(cx);
            state.set_items((0..10_000).map(|index| TreeItem::new(format!("file-{index}"), format!("File {index}"))).collect(), cx)
                .expect("Unique ids");
            state
        }),
        icons: Rc::default(),
    });
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.icons.get()) < 100, "Custom icon factories must run only for visible rows");
    let state = view.read_with(cx, |view, _| view.state.clone());
    cx.update(|window, cx| { let focus = state.read(cx).focus_handle(cx); window.focus(&focus, cx); window.simulate_a11y_activation().unwrap(); });
    cx.simulate_keystrokes("end");
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.selected_index()), Some(9999));
    assert!(state.read_with(cx, |state, _| state.scroll_handle().scroll_px_offset_for_scrollbar().y) < px(-200_000.));
    let json = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
    assert!(json.contains("Copied tree") && json.contains("File 9999"), "The copied styled wrapper must retain actual native AX content: {json}");
}
