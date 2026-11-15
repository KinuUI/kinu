use crate::{Button, PopupAlign, PopupMotion, PopupSide, Tooltip, TooltipOpenChangeReason};
use gpui::{App, Div, ElementId, IntoElement, Pixels, RenderOnce, StyleRefinement, Styled, Window};
use std::time::Duration;

/// The interaction requesting a change to application-owned preview visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewCardOpenChangeReason {
    Hover,
    Focus,
    Blur,
    TriggerPress,
    Escape,
    OutsidePress,
    Disabled,
}
impl From<TooltipOpenChangeReason> for PreviewCardOpenChangeReason {
    fn from(reason: TooltipOpenChangeReason) -> Self {
        match reason {
            TooltipOpenChangeReason::Hover => Self::Hover,
            TooltipOpenChangeReason::Focus => Self::Focus,
            TooltipOpenChangeReason::Blur => Self::Blur,
            TooltipOpenChangeReason::TriggerPress => Self::TriggerPress,
            TooltipOpenChangeReason::Escape => Self::Escape,
            TooltipOpenChangeReason::OutsidePress => Self::OutsidePress,
            TooltipOpenChangeReason::Disabled => Self::Disabled,
            TooltipOpenChangeReason::GroupSwitch => unreachable!("PreviewCard does not participate in TooltipGroup"),
        }
    }
}

/// A controlled supplementary preview that preserves normal trigger navigation.
#[derive(IntoElement)]
pub struct PreviewCard {
    inner: Tooltip,
}
impl PreviewCard {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            inner: Tooltip::new(id, open).into_preview_card(),
        }
    }
    /// Configures surface presentation without changing hover or focus ownership.
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.inner = self.inner.motion(motion);
        self
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.inner = self.inner.trigger(trigger);
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.inner = self.inner.content(content);
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.inner = self.inner.side(side);
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.inner = self.inner.align(align);
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.inner = self.inner.side_offset(offset);
        self
    }
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.inner = self.inner.align_offset(offset);
        self
    }
    pub fn open_delay(mut self, delay: Duration) -> Self {
        self.inner = self.inner.open_delay(delay);
        self
    }
    pub fn close_delay(mut self, delay: Duration) -> Self {
        self.inner = self.inner.close_delay(delay);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.inner = self.inner.disabled(disabled);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, PreviewCardOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.inner = self.inner.on_open_change(move |open, reason, window, cx| {
            change(open, reason.into(), window, cx)
        });
        self
    }
}
impl Styled for PreviewCard {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}
impl RenderOnce for PreviewCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.inner.render(window, cx)
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
