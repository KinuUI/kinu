use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, Orientation, RenderOnce, Role, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
};

/// Whether a separator conveys a boundary or is only visual decoration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeparatorKind {
    Semantic,
    Decorative,
}

/// An unfocusable separator with application-owned geometry and appearance.
///
/// Semantic separators expose their orientation to assistive technology.
/// Decorative separators render identically but contribute no accessibility node.
/// Neither variant registers input handlers, focus stops or activation actions.
#[derive(IntoElement)]
pub struct Separator {
    element: Stateful<Div>,
    orientation: Orientation,
    kind: SeparatorKind,
}
impl Separator {
    pub fn new(id: impl Into<ElementId>, orientation: Orientation, kind: SeparatorKind) -> Self {
        Self {
            element: div().id(id),
            orientation,
            kind,
        }
    }
}
impl Styled for Separator {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl RenderOnce for Separator {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        match self.kind {
            SeparatorKind::Semantic => self
                .element
                .role(Role::Splitter)
                .aria_orientation(self.orientation),
            SeparatorKind::Decorative => self.element,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Button;
    use gpui::{Context, Element as _, ParentElement, Render, TestAppContext, px};
    struct Harness;
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    #[gpui::test]
    fn semantic_separator_exposes_orientation_without_actions(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Harness);
        cx.update(|window, cx| {
            for orientation in [Orientation::Horizontal, Orientation::Vertical] {
                let element = Separator::new("separator", orientation, SeparatorKind::Semantic)
                    .render(window, cx)
                    .into_element();
                assert_eq!(element.a11y_role(), Some(Role::Splitter));
                let mut node = gpui::accesskit::Node::new(Role::Splitter);
                element.write_a11y_info(&mut node);
                assert_eq!(node.orientation(), Some(orientation));
                for action in [
                    gpui::accesskit::Action::Click,
                    gpui::accesskit::Action::Focus,
                    gpui::accesskit::Action::SetValue,
                ] {
                    assert!(!node.supports_action(action));
                }
                assert_eq!(node.numeric_value(), None);
            }
        });
    }
    #[gpui::test]
    fn decorative_separator_has_no_accessibility_role(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Harness);
        cx.update(|window, cx| {
            for orientation in [Orientation::Horizontal, Orientation::Vertical] {
                let element = Separator::new("decoration", orientation, SeparatorKind::Decorative)
                    .render(window, cx)
                    .into_element();
                assert_eq!(element.a11y_role(), None);
            }
        });
    }
    #[gpui::test]
    fn caller_geometry_is_preserved_and_separators_do_not_enter_tab_order(cx: &mut TestAppContext) {
        struct Layout {
            before: gpui::FocusHandle,
            after: gpui::FocusHandle,
        }
        impl Render for Layout {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut semantic =
                    Separator::new("semantic", Orientation::Horizontal, SeparatorKind::Semantic)
                        .w(px(200.))
                        .h(px(2.));
                semantic.element = semantic.element.debug_selector(|| "semantic".into());
                let mut decorative = Separator::new(
                    "decorative",
                    Orientation::Vertical,
                    SeparatorKind::Decorative,
                )
                .w(px(3.))
                .h(px(40.));
                decorative.element = decorative.element.debug_selector(|| "decorative".into());
                div()
                    .id("root")
                    .tab_group()
                    .child(
                        Button::new("before")
                            .track_focus(&self.before)
                            .size(px(30.)),
                    )
                    .child(semantic)
                    .child(decorative)
                    .child(Button::new("after").track_focus(&self.after).size(px(30.)))
            }
        }
        let (view, cx) = cx.add_window_view(|_, cx| Layout {
            before: cx.focus_handle(),
            after: cx.focus_handle(),
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        assert_eq!(
            cx.debug_bounds("semantic").unwrap().size,
            gpui::size(px(200.), px(2.))
        );
        assert_eq!(
            cx.debug_bounds("decorative").unwrap().size,
            gpui::size(px(3.), px(40.))
        );
        cx.update(|window, cx| {
            let before = view.read(cx).before.clone();
            before.focus(window, cx);
            window.focus_next(cx);
            assert!(view.read(cx).after.is_focused(window));
            window.focus_prev(cx);
            assert!(view.read(cx).before.is_focused(window));
        });
    }
}
