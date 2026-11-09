use crate::{
    AnyElement, App, Bounds, Element, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Pixels, Window,
};

/// Builds a `Deferred` element, which delays the layout and paint of its child.
pub fn deferred(child: impl IntoElement) -> Deferred {
    Deferred {
        child: Some(child.into_any_element()),
        priority: 0,
        clipping: DeferredClipping::Preserve,
    }
}

/// How a deferred draw handles clipping inherited from its ancestors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeferredClipping {
    /// Preserves captured rounded masks and any explicitly supplied content mask.
    /// No rectangular mask is captured when none is explicitly supplied.
    #[default]
    Preserve,
    /// Escapes ancestor clipping and clips to the window viewport instead.
    /// The visual transform and element context remain inherited.
    Viewport,
}

/// An element which delays the painting of its child until after all of
/// its ancestors, while keeping its layout as part of the current element tree.
pub struct Deferred {
    child: Option<AnyElement>,
    priority: usize,
    clipping: DeferredClipping,
}

impl Deferred {
    /// Chooses whether to preserve deferred clipping or escape to the viewport.
    /// This only changes clipping; transforms and element contexts are preserved.
    pub fn with_clipping(mut self, clipping: DeferredClipping) -> Self {
        self.clipping = clipping;
        self
    }

    /// Sets the `priority` value of the `deferred` element, which
    /// determines the drawing order relative to other deferred elements,
    /// with higher values being drawn on top. A deferred descendant always
    /// draws after its ancestor, even when its priority is lower.
    pub fn with_priority(mut self, priority: usize) -> Self {
        self.priority = priority;
        self
    }
}

impl Element for Deferred {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<crate::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout_id = self.child.as_mut().unwrap().request_layout(window, cx);
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) {
        let child = self.child.take().unwrap();
        let element_offset = window.element_offset();
        match self.clipping {
            DeferredClipping::Preserve => {
                window.defer_draw(child, element_offset, self.priority, None)
            }
            DeferredClipping::Viewport => {
                window.defer_draw_to_viewport(child, element_offset, self.priority)
            }
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }
}

impl IntoElement for Deferred {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Deferred {
    /// Sets the drawing priority. See [`Deferred::with_priority`].
    pub fn priority(mut self, priority: usize) -> Self {
        self.priority = priority;
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Context, Entity, StyleRefinement, TestAppContext, Window, anchored, deferred, div, point,
        prelude::*, px, size,
    };

    /// A stand-in for a dock panel hosting a popover (deferred draw) whose
    /// content opens another popover (a deferred draw created while
    /// prepainting the first one's content).
    struct PanelView;

    impl Render for PanelView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().key_context("Panel").size_full().child(
                deferred(
                    anchored().position(point(px(10.), px(10.))).child(
                        div().key_context("Popover").w(px(200.)).h(px(200.)).child(
                            deferred(
                                anchored().position(point(px(30.), px(30.))).child(
                                    div()
                                        .key_context("NestedMenu")
                                        .debug_selector(|| "NESTED_MENU".into())
                                        .w(px(50.))
                                        .h(px(50.)),
                                ),
                            )
                            .with_priority(2),
                        ),
                    ),
                )
                .with_priority(1),
            )
        }
    }

    struct RootView {
        panel: Entity<PanelView>,
    }

    impl Render for RootView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().key_context("Root").size_full().child(
                self.panel
                    .clone()
                    .cached(StyleRefinement::default().size_full()),
            )
        }
    }

    /// Regression test for a crash with nested deferred draws (e.g. a popover
    /// menu inside a popover hosted by a cached dock panel). Prepaint indices
    /// recorded during the deferred draw rounds must index the same
    /// `deferred_draws` vector that `reuse_prepaint` slices on the next frame;
    /// previously they were measured against a transient per-round vector, so
    /// reusing the panel's subtree grafted the wrong deferred draws and
    /// panicked in the dispatch tree.
    #[gpui::test]
    fn test_nested_deferred_draws_with_reused_views(cx: &mut TestAppContext) {
        let window = cx.open_window(size(px(800.), px(600.)), |_, cx| {
            let panel = cx.new(|_| PanelView);
            RootView { panel }
        });
        cx.run_until_parked();

        let menu_bounds = window
            .update(cx, |_, window, _| {
                window
                    .rendered_frame
                    .debug_bounds
                    .get("NESTED_MENU")
                    .copied()
            })
            .unwrap()
            .expect("NESTED_MENU debug bounds not found");
        assert_eq!(menu_bounds.size, size(px(50.), px(50.)));

        // Re-render only the root view; the panel is cached, so its subtree -
        // including both deferred draw records - is reused from the previous
        // frame.
        window.update(cx, |_, _, cx| cx.notify()).unwrap();
        cx.run_until_parked();

        // Reuse the subtree a second time, exercising ranges that were
        // themselves recorded during a reused frame.
        window.update(cx, |_, _, cx| cx.notify()).unwrap();
        cx.run_until_parked();

        // Re-render the panel itself again to prove the popovers still draw.
        window
            .update(cx, |root, _, cx| {
                root.panel.update(cx, |_, cx| cx.notify());
            })
            .unwrap();
        cx.run_until_parked();

        window
            .update(cx, |_, window, _| {
                assert_eq!(window.rendered_frame.deferred_draws.len(), 2);
                assert!(
                    window
                        .rendered_frame
                        .debug_bounds
                        .contains_key("NESTED_MENU")
                );
            })
            .unwrap();
    }
    #[gpui::test]
    fn nested_deferred_priorities_preserve_ancestry_sibling_order_and_cached_replay(
        cx: &mut TestAppContext,
    ) {
        use crate::scene::{PaintOperation, Primitive};
        use std::{cell::Cell, rc::Rc};

        // Each canvas emits a uniquely sized primitive. Reading the scene also
        // observes cached paint replay, when the canvas callback does not run.
        fn marker(width: f32) -> impl crate::IntoElement {
            crate::canvas(
                |_, _, _| (),
                |bounds, _, window, _| window.paint_quad(crate::fill(bounds, crate::rgb(0x123456))),
            )
            .w(px(width))
            .h(px(7.))
        }
        struct Child {
            renders: Rc<Cell<usize>>,
        }
        impl Render for Child {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl crate::IntoElement {
                self.renders.set(self.renders.get() + 1);
                div()
                    .id("priority-child")
                    .w(px(80.))
                    .h(px(30.))
                    .child(marker(3.))
                    .child(deferred(div().child(marker(4.))))
            }
        }
        struct Panel {
            child: Entity<Child>,
            renders: Rc<Cell<usize>>,
        }
        impl Render for Panel {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl crate::IntoElement {
                self.renders.set(self.renders.get() + 1);
                div()
                    .id("priority-parent")
                    .w(px(120.))
                    .h(px(80.))
                    .child(marker(2.))
                    // Reverse source order so FIFO cannot satisfy sibling priority.
                    .child(deferred(div().child(marker(5.))).with_priority(2))
                    .child(deferred(self.child.clone()))
            }
        }
        struct Root {
            panel: Entity<Panel>,
        }
        impl Render for Root {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl crate::IntoElement {
                div()
                    .size_full()
                    // Reverse source order so root priorities must also be honored.
                    .child(
                        deferred(
                            self.panel
                                .clone()
                                .cached(StyleRefinement::default().w(px(120.)).h(px(80.))),
                        )
                        .with_priority(10),
                    )
                    .child(deferred(div().child(marker(1.))).with_priority(5))
            }
        }
        fn assert_paint_order(window: &Window) {
            let scale = window.scale_factor();
            let markers = window
                .rendered_frame
                .scene
                .paint_operations
                .iter()
                .filter_map(|operation| match operation {
                    PaintOperation::Primitive(Primitive::Quad(quad)) => {
                        let width = quad.bounds.size.width.0 / scale;
                        let height = quad.bounds.size.height.0 / scale;
                        (height == 7. && (1. ..=5.).contains(&width)).then_some(width)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                markers,
                [1., 2., 3., 4., 5.],
                "independent priority 5, parent 10, child 0, grandchild 0, sibling 2"
            );
        }
        let panel_renders = Rc::new(Cell::new(0));
        let child_renders = Rc::new(Cell::new(0));
        let window = cx.open_window(size(px(800.), px(600.)), |_, cx| {
            let child = cx.new(|_| Child {
                renders: child_renders.clone(),
            });
            Root {
                panel: cx.new(|_| Panel {
                    child,
                    renders: panel_renders.clone(),
                }),
            }
        });
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| assert_paint_order(window))
            .unwrap();
        let initial = (panel_renders.get(), child_renders.get());
        for _ in 0..2 {
            window.update(cx, |_, _, cx| cx.notify()).unwrap();
            cx.run_until_parked();
            window
                .update(cx, |_, window, _| assert_paint_order(window))
                .unwrap();
            assert_eq!((panel_renders.get(), child_renders.get()), initial);
        }
        window
            .update(cx, |root, _, cx| {
                root.panel.update(cx, |_, cx| cx.notify());
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| assert_paint_order(window))
            .unwrap();
        assert!(panel_renders.get() > initial.0);
        let before_child = child_renders.get();
        window
            .update(cx, |root, _, cx| {
                let child = root.panel.read(cx).child.clone();
                child.update(cx, |_, cx| cx.notify());
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| assert_paint_order(window))
            .unwrap();
        assert!(child_renders.get() > before_child);
    }
}
