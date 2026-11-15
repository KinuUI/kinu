use crate::ui::popover::{presentation as popup_presentation, motion as popup_motion};
use crate::ui::utils::presentation::SurfaceLevel;
use crate::ui::button::Button;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Pixels, Refineable,
    RenderOnce, StyleRefinement, Styled, Window, div, px,
};
pub use kinu_ui::{PopupAlign, PopupSide};
use kinu_ui::{
    PopupMotion, PreviewCard as PreviewCardPrimitive,
    PreviewCardOpenChangeReason,
};
use std::time::Duration;

pub(crate) fn presentation(window: &Window, cx: &App) -> StyleRefinement {
    popup_presentation(window, cx).content.w(px(256.))
}

/// An editable supplementary preview; the primitive owns hover, focus, and delayed visibility.
#[derive(IntoElement)]
pub struct HoverCard {
    primitive: PreviewCardPrimitive,
    motion: Option<PopupMotion>,
    trigger: Button,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}
impl HoverCard {
    pub fn new(id: impl Into<ElementId>, open: bool, trigger: Button) -> Self {
        Self {
            primitive: PreviewCardPrimitive::new(id, open)
                .side(PopupSide::Bottom)
                .align(PopupAlign::Center)
                .side_offset(px(4.))
                .align_offset(px(4.)),
            motion: None,
            trigger,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.primitive = self.primitive.side(side);
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.primitive = self.primitive.align(align);
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.primitive = self.primitive.side_offset(offset);
        self
    }
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.primitive = self.primitive.align_offset(offset);
        self
    }
    pub fn open_delay(mut self, delay: Duration) -> Self {
        self.primitive = self.primitive.open_delay(delay);
        self
    }
    pub fn close_delay(mut self, delay: Duration) -> Self {
        self.primitive = self.primitive.close_delay(delay);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.primitive = self.primitive.disabled(disabled);
        self
    }
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, PreviewCardOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primitive = self.primitive.on_open_change(change);
        self
    }
}
impl Styled for HoverCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for HoverCard {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}
impl RenderOnce for HoverCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let trigger = self.trigger.into_primitive(window, cx);
        let mut content = div().children(self.children.into_iter().map(|child| SurfaceLevel::Three.scope(child)));
        content.style().refine(&presentation(window, cx));
        content.style().refine(&self.style);
        self.primitive
            .motion(self.motion.unwrap_or_else(|| popup_motion(cx)))
            .trigger(trigger)
            .content(content)
    }
}
