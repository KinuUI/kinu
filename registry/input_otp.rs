use crate::ui::utils::{input_surface, presentation::{ComponentTheme, ThemeScheme}};
use crate::theme::Theme;
use gpui::{
    App, ElementId, IntoElement, Refineable, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, px,
};
use kinu_ui::{OtpField, OtpSlotState, TextInputState};

pub(crate) struct Presentation {
    pub(crate) root: StyleRefinement,
    pub(crate) slot: StyleRefinement,
    pub(crate) first: StyleRefinement,
    pub(crate) last: StyleRefinement,
    pub(crate) active: StyleRefinement,
    pub(crate) group: StyleRefinement,
    pub(crate) transition: gpui::StyleTransition,
    pub(crate) caret_height: gpui::Pixels,
}
pub(crate) fn presentation(
    disabled: bool,
    invalid: bool,
    window: &Window,
    cx: &App,
) -> Presentation {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let metrics = tokens.size.metrics(&tokens);
    let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light };
    let state = TextInputState { hovered: false, disabled, read_only: false, invalid, focused: false, focus_visible: false, multiline: false };
    let resting = input_surface::surface(&tokens, state, scheme);
    let focused = input_surface::surface(&tokens, TextInputState { focused: true, ..state }, scheme);
    let root = StyleRefinement::default().flex().items_center().gap(px(0.))
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_color(theme.foreground).opacity(if disabled { 0.5 } else { 1. });
    let radius = px(tokens.shape.radii(&tokens).item);
    Presentation {
        root,
        slot: StyleRefinement::default().relative().flex_none()
            .size(px(metrics.control_height)).text_size(px(metrics.text_size)).line_height(px(metrics.line_height))
            .bg(resting.background).border_y_1().border_r_1().border_color(resting.border),
        first: StyleRefinement::default().border_l_1().rounded_l(radius),
        last: StyleRefinement::default().rounded_r(radius),
        active: StyleRefinement::default().border_l_1().border_color(focused.border),
        group: StyleRefinement::default(),
        transition: gpui::StyleTransition::colors(tokens.motion.animations.color.animation()),
        caret_height: px(metrics.text_size),
    }
}

/// An editable code presentation backed by one controlled numeric text document.
#[derive(IntoElement)]
pub struct InputOtp {
    primitive: OtpField,
    disabled: bool,
    invalid: bool,
    style: StyleRefinement,
    slot_style: StyleRefinement,
}
impl InputOtp {
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>, length: usize) -> Self {
        Self {
            primitive: OtpField::new(id, value, length),
            disabled: false,
            invalid: false,
            style: StyleRefinement::default(),
            slot_style: StyleRefinement::default(),
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.primitive = self.primitive.disabled(disabled);
        self
    }
    /// Changes invalid-state presentation; use Field for validation semantics.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.primitive = self.primitive.read_only(read_only);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.accessibility_label(label);
        self
    }
    pub fn slot_style(mut self, style: StyleRefinement) -> Self {
        self.slot_style = style;
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primitive = self.primitive.on_change(change);
        self
    }
}
impl Styled for InputOtp {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for InputOtp {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = presentation(self.disabled, self.invalid, window, cx);
        let disabled = self.disabled;
        let mut root = self.primitive;
        root.style().refine(&p.root);
        root.style().refine(&p.group);
        root.style().refine(&self.style);
        root.selection_color(gpui::transparent_black())
            .caret_height(p.caret_height)
            .slot_transition(p.transition.clone())
            .slot_presentation(move |state: OtpSlotState| {
                let mut slot = p.slot.clone();
                if state.index == 0 {
                    slot.refine(&p.first);
                }
                if state.index + 1 == state.length {
                    slot.refine(&p.last);
                }
                if state.active && !disabled {
                    slot.refine(&p.active);
                }
                slot.refine(&self.slot_style);
                slot
            })
    }
}
impl kinu_ui::FieldControl for InputOtp {
    type Value = SharedString;
    fn field_value(&self) -> Self::Value {
        kinu_ui::FieldControl::field_value(&self.primitive)
    }
    fn field_filled(&self) -> bool {
        kinu_ui::FieldControl::field_filled(&self.primitive)
    }
    fn field_disabled(&self) -> bool {
        kinu_ui::FieldControl::field_disabled(&self.primitive)
    }
    fn field_requires_value(&self) -> bool {
        kinu_ui::FieldControl::field_requires_value(&self.primitive)
    }
    fn field_label_behavior(&self) -> kinu_ui::FieldLabelBehavior {
        kinu_ui::FieldControl::field_label_behavior(&self.primitive)
    }
    fn with_field(mut self, binding: kinu_ui::FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.primitive = kinu_ui::FieldControl::with_field(self.primitive, binding);
        self
    }
}
