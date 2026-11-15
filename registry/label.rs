use crate::ui::field::{FieldLayout, field_label};
use gpui::{App, SharedString, Styled, Window};
use kinu_ui::FieldLabel;

/// Selects the label's presentation for text fields or choice controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelUsage {
    Default,
    Choice,
}

/// Styles a native field label while Field owns naming, focus, and activation.
pub fn label(
    text: impl Into<SharedString>,
    usage: LabelUsage,
    disabled: bool,
    window: &Window,
    cx: &App,
) -> FieldLabel {
    let layout = match usage {
        LabelUsage::Default => FieldLayout::Vertical,
        LabelUsage::Choice => FieldLayout::LeadingControl,
    };
    let mut label = field_label(text, layout, window, cx);
    if disabled {
        label.style().opacity = Some(0.5);
        label.style().mouse_cursor = Some(gpui::CursorStyle::OperationNotAllowed);
    }
    label
}
