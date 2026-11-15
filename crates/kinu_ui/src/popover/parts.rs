use crate::{
    Pressable,
    popup::{PopupAlign, PopupAxisCollision, PopupPositionOptions, PopupSide},
};
use gpui::{
    AnyElement, Div, Edges, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, div, px,
};

/// A button that requests changes to its owning popover's open value.
pub struct PopoverTrigger {
    pub(super) control: Pressable,
}
impl From<crate::Button> for PopoverTrigger {
    fn from(button: crate::Button) -> Self {
        Self {
            control: button.control,
        }
    }
}
impl PopoverTrigger {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            control: Pressable::new(id),
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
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
}
impl Styled for PopoverTrigger {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl ParentElement for PopoverTrigger {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(children);
    }
}

/// Geometry configuration independent of the popup's appearance.
pub struct PopoverPositioner {
    pub(super) options: PopupPositionOptions,
    pub(super) arrow_padding: Pixels,
}
impl PopoverPositioner {
    pub fn new() -> Self {
        Self {
            arrow_padding: px(5.),
            options: PopupPositionOptions {
                min_anchor_width: None,
                side: PopupSide::Bottom,
                align: PopupAlign::Center,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: Edges::all(px(5.)),
                side_collision: PopupAxisCollision::Flip,
                align_collision: PopupAxisCollision::FlipThenShift,
            },
        }
    }
    /// Minimum local distance between the arrow and a surface corner.
    pub fn arrow_padding(mut self, padding: Pixels) -> Self {
        assert!(
            f32::from(padding).is_finite() && f32::from(padding) >= 0.,
            "PopoverPositioner::arrow_padding requires a finite nonnegative value, received {padding:?}"
        );
        self.arrow_padding = padding;
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.options.side = side;
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.options.align = align;
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.options.side_offset = offset;
        self
    }
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.options.align_offset = offset;
        self
    }
    pub fn collision_padding(mut self, padding: Edges<Pixels>) -> Self {
        self.options.collision_padding = padding;
        self
    }
    pub fn side_collision(mut self, collision: PopupAxisCollision) -> Self {
        self.options.side_collision = collision;
        self
    }
    pub fn align_collision(mut self, collision: PopupAxisCollision) -> Self {
        self.options.align_collision = collision;
        self
    }
}
/// Where a popup moves focus during an accepted open or close transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PopoverFocusTarget {
    /// Uses the standard initial or return focus behavior.
    Default,
    /// Does not restore or redirect focus to another control.
    None,
    /// Uses a mounted control; a target removed before resolution is cancelled.
    Handle(gpui::FocusHandle),
}

/// An application-styled nonmodal dialog surface with arbitrary content.
pub struct PopoverPopup {
    pub(super) element: Stateful<Div>,
    pub(super) initial_focus: PopoverFocusTarget,
    pub(super) final_focus: PopoverFocusTarget,
}
impl PopoverPopup {
    pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            element: div().id(id),
            initial_focus: PopoverFocusTarget::Default,
            final_focus: PopoverFocusTarget::Default,
        }
    }
    /// Chooses focus after an accepted open, once the content is mounted.
    pub fn initial_focus(mut self, target: PopoverFocusTarget) -> Self {
        self.initial_focus = target;
        self
    }
    /// Chooses focus after an accepted close.
    ///
    /// Tab destinations and focus that already left through FocusOut take priority.
    /// A Handle otherwise selects its explicit destination, including outside presses.
    /// None leaves valid external focus intact and clears a removed popup focus.
    pub fn final_focus(mut self, target: PopoverFocusTarget) -> Self {
        self.final_focus = target;
        self
    }
}
impl Styled for PopoverPopup {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for PopoverPopup {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children);
    }
}

#[derive(Clone)]
pub(super) struct PopoverContext {
    pub owner: gpui::EntityId,
    pub arrow_padding: Pixels,
}
impl PartialEq for PopoverContext {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner && self.arrow_padding == other.arrow_padding
    }
}

/// A heading that provides its owning popup's accessible name.
#[derive(gpui::IntoElement)]
pub struct PopoverTitle {
    id: ElementId,
    element: Stateful<Div>,
}
impl PopoverTitle {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
        }
    }
    pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
}
impl Styled for PopoverTitle {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for PopoverTitle {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children);
    }
}
impl gpui::RenderOnce for PopoverTitle {
    fn render(self, window: &mut gpui::Window, _: &mut gpui::App) -> impl gpui::IntoElement {
        let owner = window
            .a11y_owner::<super::Popover>()
            .expect("PopoverTitle must belong to a PopoverPopup")
            .clone();
        let id: gpui::SharedString = format!("{owner}-title-{}", self.id).into();
        self.element
            .role(gpui::Role::Heading)
            .aria_level(2)
            .accessibility_id(id)
            .accessibility_name_for(owner)
    }
}
/// Content that provides supplementary accessible information about its popup.
#[derive(gpui::IntoElement)]
pub struct PopoverDescription {
    id: ElementId,
    element: Stateful<Div>,
}
impl PopoverDescription {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
        }
    }
    pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
}
impl Styled for PopoverDescription {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for PopoverDescription {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children);
    }
}
impl gpui::RenderOnce for PopoverDescription {
    fn render(self, window: &mut gpui::Window, _: &mut gpui::App) -> impl gpui::IntoElement {
        let owner = window
            .a11y_owner::<super::Popover>()
            .expect("PopoverDescription must belong to a PopoverPopup")
            .clone();
        let id: gpui::SharedString = format!("{owner}-description-{}", self.id).into();
        self.element
            .role(gpui::Role::Label)
            .accessibility_id(id)
            .accessibility_description_for(owner)
    }
}

/// Delegates the original surface box within its accessibility-owner scope.
pub(super) struct Surface {
    pub element: Stateful<Div>,
    pub owner: gpui::SharedString,
}
impl gpui::IntoElement for Surface {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl gpui::Element for Surface {
    type RequestLayoutState = <Stateful<Div> as gpui::Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as gpui::Element>::PrepaintState;
    fn id(&self) -> Option<ElementId> {
        gpui::Element::id(&self.element)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<gpui::Role> {
        gpui::Element::a11y_role(&self.element)
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        gpui::Element::write_a11y_info(&self.element, node);
    }
    fn request_layout(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        window.with_a11y_owner::<super::Popover, _>(self.owner.clone(), |window| {
            self.element.request_layout(id, inspector, window, cx)
        })
    }
    fn prepaint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Self::PrepaintState {
        window.with_a11y_owner::<super::Popover, _>(self.owner.clone(), |window| {
            self.element
                .prepaint(id, inspector, bounds, state, window, cx)
        })
    }
    fn paint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        window.with_a11y_owner::<super::Popover, _>(self.owner.clone(), |window| {
            self.element
                .paint(id, inspector, bounds, layout, prepaint, window, cx);
        });
    }
}

/// Requests dismissal through the close control's action dispatch path.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
pub(super) struct PopoverClosePress;

/// A button that requests closing its owning popup.
#[derive(gpui::IntoElement)]
pub struct PopoverClose {
    pub(super) control: Pressable,
}
impl PopoverClose {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            control: Pressable::new(id),
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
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
}
impl Styled for PopoverClose {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl ParentElement for PopoverClose {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(children);
    }
}
impl gpui::RenderOnce for PopoverClose {
    fn render(mut self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl gpui::IntoElement {
        let focus = self.control.resolve_focus(window, cx);
        self.control = self.control.track_focus(&focus);
        self.control.element = self.control.element.role(gpui::Role::Button);
        self.control
            .on_click(move |_, window, cx| {
                assert!(
                    window.is_action_available_in(&PopoverClosePress, &focus),
                    "PopoverClose must have a mounted PopoverPopup action owner"
                );
                focus.dispatch_action(&PopoverClosePress, window, cx);
            })
            .render(crate::DisabledFocus::RetainCurrent, window, cx)
    }
}
/// Resolved placement available to an arrow's children during prepaint and paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopoverArrowState {
    pub side: PopupSide,
    pub align: PopupAlign,
    /// Distance from the clamped arrow center to the anchor center in local pixels.
    pub center_offset: Pixels,
}
impl PopoverArrowState {
    pub fn current(window: &gpui::Window) -> Self {
        *window
            .element_context::<Self>()
            .expect("PopoverArrowState is available inside PopoverArrow during prepaint and paint")
    }
}

/// An unstyled arrow box positioned using the popup's resolved geometry.
///
/// Its children supply the shape. They can read PopoverArrowState during
/// prepaint or paint to draw toward the anchor after collision resolution.
#[derive(gpui::IntoElement)]
pub struct PopoverArrow {
    element: Stateful<Div>,
}
impl PopoverArrow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            element: div().id(id).absolute(),
        }
    }
}
impl Styled for PopoverArrow {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for PopoverArrow {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children);
    }
}
impl gpui::RenderOnce for PopoverArrow {
    fn render(self, window: &mut gpui::Window, _: &mut gpui::App) -> impl gpui::IntoElement {
        let context = window
            .element_context::<PopoverContext>()
            .expect("PopoverArrow must belong to a PopoverPopup");
        PositionedArrow {
            child: self.element.into_any_element(),
            padding: context.arrow_padding,
        }
    }
}
struct PositionedArrow {
    child: AnyElement,
    padding: Pixels,
}
impl gpui::IntoElement for PositionedArrow {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
fn arrow_placement(
    anchor: gpui::Bounds<Pixels>,
    popup: gpui::Bounds<Pixels>,
    arrow: gpui::Size<Pixels>,
    side: PopupSide,
    padding: Pixels,
) -> (gpui::Point<Pixels>, Pixels) {
    match side {
        PopupSide::Top | PopupSide::Bottom => {
            let minimum = popup.left() + padding;
            let maximum = (popup.right() - padding - arrow.width).max(minimum);
            let ideal = anchor.center().x - arrow.width / 2.;
            let x = ideal.clamp(minimum, maximum);
            let y = if side == PopupSide::Bottom {
                popup.top() - arrow.height
            } else {
                popup.bottom()
            };
            (gpui::point(x, y), ideal - x)
        }
        PopupSide::Left | PopupSide::Right => {
            let minimum = popup.top() + padding;
            let maximum = (popup.bottom() - padding - arrow.height).max(minimum);
            let ideal = anchor.center().y - arrow.height / 2.;
            let y = ideal.clamp(minimum, maximum);
            let x = if side == PopupSide::Right {
                popup.left() - arrow.width
            } else {
                popup.right()
            };
            (gpui::point(x, y), ideal - y)
        }
    }
}
impl gpui::Element for PositionedArrow {
    type RequestLayoutState = ();
    type PrepaintState = PopoverArrowState;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<Pixels>,
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> PopoverArrowState {
        let geometry = *window
            .element_context::<crate::popup::PopupGeometry>()
            .expect("PopoverArrow requires resolved popup geometry");
        let anchor = window
            .window_to_element(geometry.anchor)
            .expect("positioned popup transform must be invertible");
        let popup = window
            .window_to_element(geometry.position.bounds)
            .expect("positioned popup transform must be invertible");
        let (origin, center_offset) = arrow_placement(
            anchor,
            popup,
            bounds.size,
            geometry.position.side,
            self.padding,
        );
        let state = PopoverArrowState {
            side: geometry.position.side,
            align: geometry.position.align,
            center_offset,
        };
        window.with_element_offset(origin - bounds.origin, |window| {
            window.with_element_context(state, |window| {
                window.with_a11y_hidden_content(|window| self.child.prepaint(window, cx))
            })
        });
        state
    }
    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        _: &mut (),
        state: &mut PopoverArrowState,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        window.with_element_context(*state, |window| {
            window.with_a11y_hidden_content(|window| self.child.paint(window, cx))
        });
    }
}
