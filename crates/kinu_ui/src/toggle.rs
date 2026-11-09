use crate::{DisabledFocus, Pressable, SelectionHandler, boolean_activation};
use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Toggled, Window,
};
use std::rc::Rc;

/// An application-controlled toggle button without presentation styles.
///
/// Pointer, Enter, Space and accessibility activation request the inverse
/// pressed value. The caller decides whether to persist it. The accessible
/// button label stays stable while the pressed state changes independently.
#[derive(IntoElement)]
pub struct Toggle {
    pub(super) control: Pressable,
    pub(super) pressed: bool,
    change: Option<SelectionHandler<bool>>,
}
impl Toggle {
    pub fn new(id: impl Into<ElementId>, pressed: bool) -> Self {
        Self {
            control: Pressable::new(id),
            pressed,
            change: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.control = self.control.track_focus(focus);
        self
    }
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.control = self.control.tab_stop(tab_stop);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(label);
        self
    }
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.hover(style);
        self
    }
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.active(style);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus_visible(style);
        self
    }
    pub fn on_change(mut self, change: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl Styled for Toggle {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl ParentElement for Toggle {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}
impl RenderOnce for Toggle {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.control.element = self
            .control
            .element
            .role(Role::Button)
            .aria_toggled(Toggled::from(self.pressed));
        self.control.activation = Some(boolean_activation(self.pressed, self.change));
        self.control
            .render(DisabledFocus::RetainCurrent, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Button;
    use crate::test_support::draw;
    use crate::test_support::key;
    use gpui::{
        Context, Element as _, InteractiveElement, Modifiers, Render, Role, TestAppContext,
        Toggled, div, point, px,
    };
    struct Harness {
        pressed: bool,
        disabled: bool,
        reject: bool,
        changes: usize,
        parent_clicks: usize,
        after_clicks: usize,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("root")
                .tab_group()
                .on_click(cx.listener(|this, _, _, _| this.parent_clicks += 1))
                .child(
                    Toggle::new("bold", self.pressed)
                        .disabled(self.disabled)
                        .accessibility_label("Bold")
                        .size(px(40.))
                        .on_change(cx.listener(|this, pressed: &bool, _, cx| {
                            this.changes += 1;
                            if !this.reject {
                                this.pressed = *pressed;
                            }
                            cx.notify();
                        })),
                )
                .child(Button::new("after").size(px(40.)).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.after_clicks += 1;
                        cx.notify();
                    },
                )))
        }
    }
    fn harness() -> Harness {
        Harness {
            pressed: false,
            disabled: false,
            reject: false,
            changes: 0,
            parent_clicks: 0,
            after_clicks: 0,
        }
    }

    #[gpui::test]
    fn pointer_keyboard_and_controlled_rejection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        draw(cx);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        draw(cx);
        cx.update(|_, cx| assert!(view.read(cx).pressed));
        key(cx, "space");
        cx.update(|_, cx| assert!(!view.read(cx).pressed));
        key(cx, "enter");
        cx.update(|window, cx| {
            assert!(view.read(cx).pressed);
            assert_eq!(view.read(cx).changes, 3);
            assert_eq!(view.read(cx).parent_clicks, 0);
            view.update(cx, |this, cx| {
                this.reject = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| {
            assert!(view.read(cx).pressed);
            assert_eq!(view.read(cx).changes, 4);
        });
    }
    #[gpui::test]
    fn disabled_toggle_blocks_activation_and_skips_tab(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Harness {
            disabled: true,
            ..harness()
        });
        draw(cx);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        key(cx, "space");
        key(cx, "enter");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).changes, 0);
            assert_eq!(view.read(cx).parent_clicks, 0);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after_clicks, 1));
    }
    #[gpui::test]
    fn accessibility_exposes_a_button_with_pressed_state_and_stable_label(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| harness());
        cx.update(|window, cx| {
            let focus = cx.focus_handle();
            for pressed in [false, true] {
                let element = Toggle::new("semantics", pressed)
                    .track_focus(&focus)
                    .accessibility_label("Bold")
                    .render(window, cx)
                    .into_element();
                assert_eq!(element.a11y_role(), Some(Role::Button));
                let mut node = gpui::accesskit::Node::new(Role::Button);
                element.write_a11y_info(&mut node);
                assert_eq!(node.label(), Some("Bold"));
                assert_eq!(node.toggled(), Some(Toggled::from(pressed)));
            }
        });
    }
}
