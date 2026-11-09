use super::button::ButtonGroupPosition;
use gpui::{
    AnyElement, App, ElementContextScope, IntoElement, ParentElement, RenderOnce, Window,
    prelude::*,
};

#[derive(IntoElement)]
pub struct ButtonGroup {
    id: gpui::ElementId,
    children: Vec<AnyElement>,
    vertical: bool,
}
impl ButtonGroup {
    pub fn new(id: impl Into<gpui::ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            vertical: false,
        }
    }
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
}
impl ParentElement for ButtonGroup {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}
impl RenderOnce for ButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.children.len();
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_, _| Vec::<gpui::FocusHandle>::new());
        let handles = state.update(cx, |handles, cx| {
            handles.resize_with(count, || cx.focus_handle());
            handles.clone()
        });
        let paint_handles = handles.clone();
        gpui::div()
            .with_dynamic_paint_order(move |window, cx| {
                let mut order = (0..paint_handles.len()).collect::<Vec<_>>();
                order.sort_by_key(|index| {
                    window.last_input_was_keyboard()
                        && paint_handles[*index].contains_focused(window, cx)
                });
                order.into_iter().collect()
            })
            .id(self.id)
            .role(gpui::Role::Group)
            .flex()
            .when(self.vertical, |s| s.flex_col())
            .children(self.children.into_iter().enumerate().map(|(i, child)| {
                gpui::div()
                    .id(("group-child", i))
                    .flex()
                    .flex_none()
                    .track_focus(&handles[i])
                    .child(ElementContextScope::new(
                        ButtonGroupPosition {
                            first: i == 0,
                            last: i + 1 == count,
                            vertical: self.vertical,
                        },
                        child,
                    ))
            }))
    }
}
