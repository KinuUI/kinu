pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod field {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/field.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/field.rs"
                ));
            }
        }
    }
}

mod checkbox_example {
    include!("../src/components/field_checkbox.rs");
}
mod fieldset_example {
    include!("../src/components/field_fieldset.rs");
}

mod example_layout {
    use gpui::{
        AnyElement, AnyView, App, AppContext, Bounds, Context, Element, ElementId, GlobalElementId,
        InspectorElementId, IntoElement, LayoutId, Pixels, Render, TestAppContext, Window, div,
        prelude::*, px,
    };
    use std::{cell::Cell, rc::Rc};

    struct MeasuredPreview {
        child: AnyElement,
        measured: Rc<Cell<Option<Bounds<Pixels>>>>,
    }
    impl IntoElement for MeasuredPreview {
        type Element = Self;
        fn into_element(self) -> Self {
            self
        }
    }
    impl Element for MeasuredPreview {
        type RequestLayoutState = ();
        type PrepaintState = ();
        fn id(&self) -> Option<ElementId> {
            None
        }
        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }
        fn request_layout(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, ()) {
            (self.child.request_layout(window, cx), ())
        }
        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            bounds: Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            self.child.prepaint(window, cx);
            self.measured.set(Some(window.element_to_window(bounds)));
        }
        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            self.child.paint(window, cx);
        }
    }
    struct CenteredPreview {
        child: AnyView,
        width: Pixels,
        measured: Rc<Cell<Option<Bounds<Pixels>>>>,
    }
    impl Render for CenteredPreview {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(self.width)
                .flex()
                .flex_col()
                .items_center()
                .child(MeasuredPreview {
                    child: self.child.clone().into_any_element(),
                    measured: self.measured.clone(),
                })
        }
    }
    fn measure(
        cx: &mut TestAppContext,
        width: Pixels,
        create: impl FnOnce(&mut App) -> AnyView,
    ) -> Bounds<Pixels> {
        cx.update(|cx| crate::ui::utils::presentation::install_fonts(cx).expect("Flow fonts must load"));
        let measured = Rc::new(Cell::new(None));
        let (_, cx) = cx.add_window_view(|_, cx| CenteredPreview {
            child: create(cx),
            width,
            measured: measured.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        measured.get().expect("actual preview must prepaint")
    }

    #[gpui::test]
    fn checkbox_preview_fills_available_width_without_multiline_label_collapse(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        for width in [400., 300.] {
            let bounds = measure(cx, px(width), |cx| {
                cx.new(super::checkbox_example::FieldCheckboxPreview::new)
                    .into()
            });
            assert_eq!(
                bounds.size.width,
                px(width.min(384.)),
                "actual Checkbox example collapsed in a centered parent: {bounds:?}"
            );
            assert!(
                bounds.size.height <= px(128.),
                "Checkbox example must fit naturally without clipping or forced height: {bounds:?}"
            );
        }
    }
    #[gpui::test]
    fn address_fieldset_preview_fills_the_same_responsive_wrapper(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        for width in [400., 300.] {
            let bounds = measure(cx, px(width), |cx| {
                cx.new(super::fieldset_example::FieldFieldsetPreview::new)
                    .into()
            });
            assert_eq!(
                bounds.size.width,
                px(width.min(384.)),
                "actual Address example collapsed in a centered parent: {bounds:?}"
            );
            assert!(
                bounds.size.height > px(128.),
                "Address example must retain its multi-field natural height: {bounds:?}"
            );
        }
    }
}
