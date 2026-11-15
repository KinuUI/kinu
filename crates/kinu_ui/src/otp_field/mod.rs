use crate::input::{TextCells, TextControl};
use gpui::{
    App, ElementId, IntoElement, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, Window,
};
use std::rc::Rc;

/// Frame-local presentation facts for one cell in the numeric document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtpSlotState {
    pub index: usize,
    pub length: usize,
    pub active: bool,
    pub focus_visible: bool,
}

/// A controlled numeric code edited as one native text document.
#[derive(IntoElement)]
pub struct OtpField {
    control: TextControl,
    length: usize,
    slot_style: StyleRefinement,
    slot_focus_visible: StyleRefinement,
    slot_presentation: Option<Rc<dyn Fn(OtpSlotState) -> StyleRefinement>>,
    slot_transition: Option<gpui::StyleTransition>,
    caret_height: Option<Pixels>,
}
impl OtpField {
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>, length: usize) -> Self {
        let value = value.into();
        assert!(
            length > 0,
            "OtpField length must be positive; received {length}"
        );
        assert!(
            value.len() <= length && value.bytes().all(|byte| byte.is_ascii_digit()),
            "OtpField value must contain at most {length} ASCII digits; received {value:?}"
        );
        Self {
            control: TextControl::new(id, value),
            length,
            slot_style: StyleRefinement::default(),
            slot_focus_visible: StyleRefinement::default(),
            slot_presentation: None,
            slot_transition: None,
            caret_height: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.control = self.control.read_only(read_only);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(label);
        self
    }
    /// Applies presentation to each code cell without creating separate editors.
    pub fn slot_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.slot_style = style(StyleRefinement::default());
        self
    }
    /// Applies keyboard focus presentation to the active code cell.
    pub fn slot_focus_visible(
        mut self,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.slot_focus_visible = style(StyleRefinement::default());
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.control = self.control.on_change(change);
        self
    }
    /// Styles individual cells without creating additional text editors.
    pub fn slot_presentation(
        mut self,
        style: impl Fn(OtpSlotState) -> StyleRefinement + 'static,
    ) -> Self {
        self.slot_presentation = Some(Rc::new(style));
        self
    }
    pub fn slot_transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.slot_transition = Some(transition);
        self
    }
    pub fn caret_height(mut self, height: Pixels) -> Self {
        assert!(
            height > gpui::px(0.),
            "OtpField caret height must be positive; received {height:?}"
        );
        self.caret_height = Some(height);
        self
    }
    /// Sets selection ink independently of the controlled document's selection.
    pub fn selection_color(mut self, color: impl Into<gpui::Hsla>) -> Self {
        self.control = self.control.selection_color(color);
        self
    }
}
impl Styled for OtpField {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl crate::FieldControl for OtpField {
    type Value = SharedString;
    fn field_value(&self) -> Self::Value {
        self.control.field_value()
    }
    fn field_filled(&self) -> bool {
        self.control.field_filled()
    }
    fn field_disabled(&self) -> bool {
        self.control.field_disabled()
    }
    fn field_requires_value(&self) -> bool {
        self.control.field_requires_value()
    }
    fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
        crate::FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
        self.control = self.control.with_field(binding);
        self
    }
}
impl RenderOnce for OtpField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.control
            .cells(TextCells {
                length: self.length,
                style: self.slot_style,
                focus_visible: self.slot_focus_visible,
                presentation: self.slot_presentation,
                transition: self.slot_transition,
                caret_height: self.caret_height,
            })
            .render(window, cx)
    }
}

#[cfg(test)]
mod tests;
