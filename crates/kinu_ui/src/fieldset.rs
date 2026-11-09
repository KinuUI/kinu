use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Refineable,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, div,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct FieldsetContext {
    disabled: bool,
}
pub(crate) fn controls_disabled(window: &Window) -> bool {
    window
        .element_context::<FieldsetContext>()
        .is_some_and(|context| context.disabled)
}

/// An accessible group label associated with its Fieldset, independent of Field labels.
/// It does not focus or activate an individual control when clicked.
pub struct FieldsetLegend {
    element: Stateful<Div>,
    text: SharedString,
    disabled_style: Option<StyleRefinement>,
}
impl FieldsetLegend {
    pub fn new(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            element: div().id("fieldset-legend").child(text.clone()),
            text,
            disabled_style: None,
        }
    }
    pub fn when_disabled(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.disabled_style = Some(style(StyleRefinement::default()));
        self
    }
}
impl Styled for FieldsetLegend {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

/// Groups related controls under a shared legend without owning their values or
/// validation. Disabled state is inherited by descendant controls and nested
/// fieldsets, including those inside layout elements or cached entity views.
#[derive(IntoElement)]
pub struct Fieldset {
    id: ElementId,
    element: Stateful<Div>,
    children: Vec<AnyElement>,
    legend: Option<FieldsetLegend>,
    disabled: bool,
    disabled_style: Option<StyleRefinement>,
}
impl Fieldset {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            id: id.clone(),
            element: div().id(id),
            children: Vec::new(),
            legend: None,
            disabled: false,
            disabled_style: None,
        }
    }
    pub fn legend(mut self, legend: FieldsetLegend) -> Self {
        self.legend = Some(legend);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Supplies an accessible group name when no legend is rendered.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    pub fn when_disabled(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.disabled_style = Some(style(StyleRefinement::default()));
        self
    }
}
impl Styled for Fieldset {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for Fieldset {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children)
    }
}
impl RenderOnce for Fieldset {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled || controls_disabled(window);
        let mut element = self.element.role(Role::Group).aria_disabled(disabled);
        if disabled {
            if let Some(style) = self.disabled_style {
                element.style().refine(&style);
            }
        }
        if let Some(mut legend) = self.legend {
            let identity = window.use_keyed_state((self.id, "fieldset-identity"), cx, |_, _| ());
            let label: SharedString =
                format!("kinu-fieldset-{:?}-legend", identity.entity_id()).into();
            if disabled {
                if let Some(style) = legend.disabled_style {
                    legend.element.style().refine(&style);
                }
            }
            element = element.aria_labelled_by(label.clone()).child(
                legend
                    .element
                    .role(Role::Label)
                    .aria_value(legend.text)
                    .accessibility_id(label),
            );
        }
        super::ElementContextScope::new(
            FieldsetContext { disabled },
            element.children(self.children),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Button, CheckState, Checkbox, Field, FieldActions, FieldError, FieldErrorMatch, FieldLabel,
        FieldState, FieldValidationMode, Input, NumberField, NumberFieldInput, Slider, SliderScale,
        SliderThumb, SliderTrack, SliderValue, Switch,
        test_support::{draw as draw_frame, key},
    };
    use gpui::{
        AppContext, Context, Entity, FocusHandle, Render, StyleRefinement, TestAppContext,
        VisualTestContext, canvas, deferred, point, px,
    };
    use std::{cell::RefCell, rc::Rc};
    fn draw(cx: &mut VisualTestContext) {
        draw_frame(cx);
        cx.run_until_parked();
        draw_frame(cx);
        cx.run_until_parked();
    }
    fn focus(handle: FocusHandle, cx: &mut VisualTestContext) {
        cx.update(|w, cx| {
            w.activate_window();
            handle.focus(w, cx);
        });
        draw(cx);
    }
    struct Harness {
        disabled: bool,
        nested_disabled: bool,
        tax_disabled: bool,
        company: SharedString,
        tax: SharedString,
        outside: SharedString,
        checked: bool,
        company_focus: FocusHandle,
        tax_focus: FocusHandle,
        outside_focus: FocusHandle,
        company_state: Option<FieldState>,
        tax_state: Option<FieldState>,
        company_actions: FieldActions,
        clicks: usize,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let company = Field::new(
                "company-field",
                Input::new("company", self.company.clone())
                    .track_focus(&self.company_focus)
                    .w(px(200.))
                    .h(px(32.))
                    .on_change(cx.listener(|v, text: &SharedString, _, cx| {
                        v.company = text.clone();
                        cx.notify();
                    })),
            )
            .label(FieldLabel::new("Company"))
            .required("Company is required")
            .error(FieldError::new(FieldErrorMatch::Invalid))
            .actions(&self.company_actions)
            .validation_mode(FieldValidationMode::OnSubmit)
            .flex()
            .flex_col()
            .on_state_change(cx.listener(|v, state: &FieldState, _, cx| {
                v.company_state = Some(state.clone());
                cx.notify();
            }));
            let tax = Field::new(
                "tax-field",
                Input::new("tax", self.tax.clone())
                    .disabled(self.tax_disabled)
                    .track_focus(&self.tax_focus)
                    .w(px(200.))
                    .h(px(32.))
                    .on_change(cx.listener(|v, text: &SharedString, _, cx| {
                        v.tax = text.clone();
                        cx.notify();
                    })),
            )
            .label(FieldLabel::new("Tax ID"))
            .flex()
            .flex_col()
            .on_state_change(cx.listener(|v, state: &FieldState, _, cx| {
                v.tax_state = Some(state.clone());
                cx.notify();
            }));
            let mut legend = FieldsetLegend::new("Billing details").h(px(24.));
            legend.element = legend.element.debug_selector(|| "legend".into());
            div()
                .id("root")
                .tab_group()
                .flex()
                .flex_col()
                .child(
                    Fieldset::new("billing")
                        .disabled(self.disabled)
                        .legend(legend)
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().child(company))
                        .child(
                            Fieldset::new("nested")
                                .disabled(self.nested_disabled)
                                .flex()
                                .flex_col()
                                .child(tax),
                        )
                        .child(
                            Checkbox::new(
                                "check",
                                if self.checked {
                                    CheckState::Checked
                                } else {
                                    CheckState::Unchecked
                                },
                            )
                            .size(px(24.))
                            .on_change(cx.listener(
                                |v, c: &CheckState, _, cx| {
                                    v.checked = *c == CheckState::Checked;
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .child(
                    Input::new("outside", self.outside.clone())
                        .track_focus(&self.outside_focus)
                        .w(px(200.))
                        .h(px(32.))
                        .on_change(cx.listener(|v, text: &SharedString, _, cx| {
                            v.outside = text.clone();
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("after")
                        .size(px(32.))
                        .child("After")
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.clicks += 1;
                            cx.notify();
                        })),
                )
        }
    }
    fn setup(cx: &mut TestAppContext) -> (Entity<Harness>, &mut VisualTestContext) {
        let (v, cx) = cx.add_window_view(|_, cx| Harness {
            disabled: false,
            nested_disabled: false,
            tax_disabled: false,
            company: "".into(),
            tax: "".into(),
            outside: "".into(),
            checked: false,
            company_focus: cx.focus_handle(),
            tax_focus: cx.focus_handle(),
            outside_focus: cx.focus_handle(),
            company_state: None,
            tax_state: None,
            company_actions: FieldActions::new(),
            clicks: 0,
        });
        draw(cx);
        (v, cx)
    }
    #[gpui::test]
    fn disabled_propagates_through_layout_nested_fields_and_restores_values(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = setup(cx);
        let f = cx.update(|_, cx| v.read(cx).company_focus.clone());
        focus(f, cx);
        cx.simulate_input("Kinu");
        draw(cx);
        v.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_input("ignored");
        key(cx, "backspace");
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.company, "Kinu");
            assert!(v.company_state.as_ref().unwrap().disabled);
            assert!(v.tax_state.as_ref().unwrap().disabled);
        });
        cx.update(|w, cx| w.focus_next(cx));
        draw(cx);
        cx.simulate_input("Outside");
        draw(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).outside, "Outside"));
        v.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        draw(cx);
        let f = cx.update(|_, cx| v.read(cx).company_focus.clone());
        focus(f, cx);
        key(cx, "end");
        cx.simulate_input(" UI");
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.company, "Kinu UI");
            assert!(!v.company_state.as_ref().unwrap().disabled);
            assert!(!v.tax_state.as_ref().unwrap().disabled);
        });
    }
    #[gpui::test]
    fn nested_and_individual_disabled_states_cannot_override_parent(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        v.update(cx, |v, cx| {
            v.nested_disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert!(!v.company_state.as_ref().unwrap().disabled);
            assert!(v.tax_state.as_ref().unwrap().disabled);
        });
        v.update(cx, |v, cx| {
            v.nested_disabled = false;
            v.tax_disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.update(|_, cx| assert!(v.read(cx).tax_state.as_ref().unwrap().disabled));
        v.update(cx, |v, cx| {
            v.tax_disabled = false;
            v.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert!(v.company_state.as_ref().unwrap().disabled);
            assert!(v.tax_state.as_ref().unwrap().disabled);
        });
    }
    #[gpui::test]
    fn legend_click_does_not_activate_or_focus_a_control(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        let f = cx.update(|_, cx| v.read(cx).outside_focus.clone());
        focus(f, cx);
        let p = cx.debug_bounds("legend").unwrap().center();
        cx.simulate_click(p, gpui::Modifiers::default());
        draw(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(!v.checked);
            assert!(v.outside_focus.is_focused(w));
            assert!(v.company.is_empty());
        });
    }
    #[gpui::test]
    fn disabled_fields_suppress_required_validation_then_recover(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        cx.update(|w, cx| v.read(cx).company_actions.validate(w));
        draw(cx);
        cx.update(|_, cx| assert!(v.read(cx).company_state.as_ref().unwrap().invalid()));
        v.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.update(|_, cx| assert!(!v.read(cx).company_state.as_ref().unwrap().invalid()));
        v.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        draw(cx);
        cx.update(|_, cx| assert!(v.read(cx).company_state.as_ref().unwrap().invalid()));
        let f = cx.update(|_, cx| v.read(cx).company_focus.clone());
        focus(f, cx);
        cx.simulate_input("Kinu");
        draw(cx);
        cx.update(|_, cx| assert!(!v.read(cx).company_state.as_ref().unwrap().invalid()));
    }
    #[derive(Clone, Copy)]
    enum Placement {
        Inline,
        Deferred,
        NestedDeferred,
    }
    struct CachedChild {
        renders: usize,
        disabled: Option<bool>,
        focus: FocusHandle,
        value: SharedString,
        painted: Rc<RefCell<Option<bool>>>,
    }
    impl Render for CachedChild {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            self.disabled = window
                .element_context::<FieldsetContext>()
                .map(|c| c.disabled);
            let painted = self.painted.clone();
            div()
                .size_full()
                .child(
                    Input::new("cached-input", self.value.clone())
                        .track_focus(&self.focus)
                        .w(px(200.))
                        .h(px(32.))
                        .on_change(cx.listener(|v, text: &SharedString, _, cx| {
                            v.value = text.clone();
                            cx.notify();
                        })),
                )
                .child(
                    canvas(
                        |_, _, _| (),
                        move |_, _, w, _| {
                            *painted.borrow_mut() =
                                w.element_context::<FieldsetContext>().map(|c| c.disabled);
                        },
                    )
                    .absolute()
                    .size_full(),
                )
        }
    }
    struct CachedRoot {
        disabled: bool,
        child: Entity<CachedChild>,
        placement: Placement,
    }
    impl Render for CachedRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let child = self
                .child
                .clone()
                .cached(StyleRefinement::default().w(px(200.)).h(px(32.)));
            let child = match self.placement {
                Placement::Inline => child.into_any_element(),
                Placement::Deferred => deferred(child).into_any_element(),
                Placement::NestedDeferred => {
                    deferred(div().child(deferred(child))).into_any_element()
                }
            };
            Fieldset::new("cached-fieldset")
                .disabled(self.disabled)
                .w(px(200.))
                .child(child)
        }
    }
    #[gpui::test]
    fn context_changes_invalidate_cached_views_and_follow_nested_deferred_draws(
        cx: &mut TestAppContext,
    ) {
        for placement in [
            Placement::Inline,
            Placement::Deferred,
            Placement::NestedDeferred,
        ] {
            let (root, cx) = cx.add_window_view(|_, cx| CachedRoot {
                disabled: false,
                placement,
                child: cx.new(|cx| CachedChild {
                    renders: 0,
                    disabled: None,
                    focus: cx.focus_handle(),
                    value: "saved".into(),
                    painted: Rc::new(RefCell::new(None)),
                }),
            });
            draw(cx);
            let child = cx.update(|_, cx| root.read(cx).child.clone());
            cx.update(|_, cx| {
                let c = child.read(cx);
                assert_eq!(c.disabled, Some(false));
                assert_eq!(*c.painted.borrow(), Some(false));
            });
            let initial = cx.update(|_, cx| child.read(cx).renders);
            root.update(cx, |_, cx| cx.notify());
            draw(cx);
            cx.update(|_, cx| {
                assert_eq!(
                    child.read(cx).renders,
                    initial,
                    "unchanged context should preserve cache"
                )
            });
            root.update(cx, |r, cx| {
                r.disabled = true;
                cx.notify();
            });
            draw(cx);
            cx.update(|_, cx| {
                let c = child.read(cx);
                assert!(c.renders > initial);
                assert_eq!(c.disabled, Some(true));
                assert_eq!(*c.painted.borrow(), Some(true));
            });
            root.update(cx, |r, cx| {
                r.disabled = false;
                cx.notify();
            });
            draw(cx);
            cx.update(|_, cx| {
                let c = child.read(cx);
                assert_eq!(c.disabled, Some(false));
                assert_eq!(*c.painted.borrow(), Some(false));
                assert_eq!(c.value, "saved");
            });
        }
    }
    #[gpui::test]
    fn standalone_controls_in_disabled_fieldsets_ignore_activation(cx: &mut TestAppContext) {
        struct Controls {
            number: Option<f64>,
            checked: bool,
            switched: bool,
            clicks: usize,
            focus: FocusHandle,
            slider: SliderValue,
        }
        impl Render for Controls {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                Fieldset::new("disabled")
                    .disabled(true)
                    .flex()
                    .flex_col()
                    .child(
                        Button::new("button")
                            .track_focus(&self.focus)
                            .focusable_when_disabled(true)
                            .size(px(24.))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.clicks += 1;
                                cx.notify();
                            })),
                    )
                    .child(
                        Checkbox::new("check", CheckState::Unchecked)
                            .size(px(24.))
                            .on_change(cx.listener(|v, _, _, cx| {
                                v.checked = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        Switch::new("switch", false)
                            .size(px(24.))
                            .on_change(cx.listener(|v, _, _, cx| {
                                v.switched = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        NumberField::new("number", self.number)
                            .input(NumberFieldInput::new().w(px(100.)).h(px(32.)))
                            .on_change(cx.listener(|v, c: &crate::NumberFieldChange, _, cx| {
                                v.number = c.value;
                                cx.notify();
                            })),
                    )
                    .child(
                        Slider::new(
                            "slider",
                            self.slider.clone(),
                            SliderScale::new(0., 100., 1., 10.),
                            SliderTrack::new(div()).w(px(200.)).h(px(4.)),
                        )
                        .w(px(200.))
                        .h(px(24.))
                        .thumb(SliderThumb::new("thumb", "Volume").size(px(16.)))
                        .on_change(cx.listener(
                            |v, c: &crate::SliderChange, _, cx| {
                                v.slider = c.value.clone();
                                cx.notify();
                            },
                        )),
                    )
            }
        }
        let (v, cx) = cx.add_window_view(|_, cx| Controls {
            number: Some(5.),
            checked: false,
            switched: false,
            clicks: 0,
            focus: cx.focus_handle(),
            slider: SliderValue::Single(25.),
        });
        draw(cx);
        for y in [12., 36., 60., 88., 116.] {
            let p = point(px(10.), px(y));
            cx.simulate_click(p, gpui::Modifiers::default());
            key(cx, "space");
            key(cx, "up");
            cx.simulate_input("9");
            draw(cx);
        }
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert_eq!(v.number, Some(5.));
            assert_eq!(v.slider, SliderValue::Single(25.));
            assert!(!v.checked && !v.switched);
            assert_eq!(v.clicks, 0);
            assert!(!v.focus.is_focused(w));
        });
    }
    #[gpui::test]
    fn reenabled_fields_validate_values_changed_by_the_application_while_disabled(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = setup(cx);
        cx.update(|w, cx| v.read(cx).company_actions.validate(w));
        draw(cx);
        cx.update(|_, cx| assert!(v.read(cx).company_state.as_ref().unwrap().invalid()));
        v.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        draw(cx);
        v.update(cx, |v, cx| {
            v.company = "Updated by the application".into();
            cx.notify();
        });
        draw(cx);
        v.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        draw(cx);
        cx.update(|_, cx| assert!(!v.read(cx).company_state.as_ref().unwrap().invalid()));
        v.update(cx, |v, cx| {
            v.disabled = true;
            v.company = "".into();
            cx.notify();
        });
        draw(cx);
        v.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        draw(cx);
        cx.update(|_, cx| assert!(v.read(cx).company_state.as_ref().unwrap().invalid()));
    }
}
