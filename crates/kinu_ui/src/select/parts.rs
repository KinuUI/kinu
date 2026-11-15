use crate::{
    Pressable,
    popup::{PopupAlign, PopupAxisCollision, PopupPositionOptions, PopupSide},
};
use gpui::{
    AnyElement, App, Bounds, Div, Edges, Element, ElementContextScope, ElementId, GlobalElementId,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, Orientation, ParentElement,
    Pixels, Refineable, RenderOnce, SharedString, Stateful, StyleRefinement, Styled, Window, div,
    px,
};
use std::{cell::Cell, rc::Rc};

pub(super) struct TextMeasurement {
    pub window_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub layout_id: Rc<Cell<Option<LayoutId>>>,
}
impl TextMeasurement {
    pub fn new() -> Self {
        Self {
            window_bounds: Rc::new(Cell::new(None)),
            layout_id: Rc::new(Cell::new(None)),
        }
    }
}

#[derive(Clone)]
pub(super) struct TextContext {
    pub text: Option<SharedString>,
    pub labels: Rc<[SharedString]>,
    pub selected: bool,
    pub measurement: Rc<TextMeasurement>,
}
impl PartialEq for TextContext {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.labels == other.labels
            && self.selected == other.selected
            && Rc::ptr_eq(&self.measurement, &other.measurement)
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct ItemTextContext(pub TextContext);

fn item_text_context<'a>(window: &'a Window, part: &str) -> &'a TextContext {
    &window
        .element_context::<ItemTextContext>()
        .unwrap_or_else(|| panic!("{part} must belong to a SelectItem"))
        .0
}

/// A styled trigger descriptor whose input and combobox semantics belong to Select.
pub struct SelectTrigger {
    pub(super) control: Pressable,
    pub(super) has_content: bool,
    pub(super) focus_style: Option<StyleRefinement>,
}
impl SelectTrigger {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            control: Pressable::new(id),
            has_content: false,
            focus_style: None,
        }
    }
    /// Disables only this trigger's input and tab stop.
    /// The root value and an externally opened popup remain controlled separately.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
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
        self.focus_style = Some(style(StyleRefinement::default()));
        self
    }
    pub fn disabled_style(
        mut self,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.control.disabled_style = Some(style(StyleRefinement::default()));
        self
    }
}
impl Styled for SelectTrigger {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl ParentElement for SelectTrigger {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.has_content = true;
        self.control.extend(children);
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct ValueOwner {
    pub entity: gpui::EntityId,
    pub component: ElementId,
    pub value_type: std::any::TypeId,
    pub value_type_name: &'static str,
}
impl ValueOwner {
    pub(super) fn new<T: 'static>(entity: gpui::EntityId, component: ElementId) -> Self {
        Self {
            entity,
            component,
            value_type: std::any::TypeId::of::<T>(),
            value_type_name: std::any::type_name::<T>(),
        }
    }
}
#[derive(Clone, PartialEq)]
pub(super) struct ValueContext<T> {
    pub owner: gpui::EntityId,
    pub value: Rc<crate::Selection<T>>,
}

#[derive(IntoElement)]
struct TypedValueRenderer<T: Clone + PartialEq + 'static> {
    build: Box<dyn FnOnce(&crate::Selection<T>) -> AnyElement>,
}
impl<T: Clone + PartialEq + 'static> RenderOnce for TypedValueRenderer<T> {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let owner = window
            .element_context::<ValueOwner>()
            .expect("SelectValue::render_value must belong to a Select root");
        assert!(
            owner.value_type == std::any::TypeId::of::<T>(),
            "SelectValue::render_value requested Selection<{}>, but the closest Select {} owns Selection<{}>",
            std::any::type_name::<T>(),
            owner.component,
            owner.value_type_name
        );
        let value = window
            .element_context::<ValueContext<T>>()
            .unwrap_or_else(|| {
                panic!(
                    "SelectValue::render_value for Select {} must belong to its SelectTrigger",
                    owner.component
                )
            });
        assert!(
            value.owner == owner.entity,
            "SelectValue::render_value for Select {} cannot use another Select's trigger value context",
            owner.component
        );
        (self.build)(value.value.as_ref())
    }
}

enum ValueContent {
    Automatic,
    Children(Vec<AnyElement>),
    Renderer(AnyElement),
}
impl ValueContent {
    fn children(self) -> Option<Vec<AnyElement>> {
        match self {
            Self::Automatic => None,
            Self::Children(children) => Some(children),
            Self::Renderer(renderer) => Some(vec![renderer]),
        }
    }
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        match self {
            Self::Children(current) => current.extend(children),
            Self::Automatic | Self::Renderer(_) => {
                *self = Self::Children(children.into_iter().collect())
            }
        }
    }
}

enum ValuePlaceholder {
    Text(SharedString),
    Content(AnyElement),
}

/// Displays selection content or the supplied empty-state text.
#[derive(IntoElement)]
pub struct SelectValue {
    element: Stateful<Div>,
    content: ValueContent,
    placeholder: ValuePlaceholder,
    pub(super) label_renderer: Option<super::presentation::LabelRenderer>,
    format_labels: Option<Rc<dyn Fn(&[SharedString]) -> SharedString>>,
}
impl SelectValue {
    pub fn new(placeholder: impl Into<SharedString>) -> Self {
        let placeholder: SharedString = placeholder.into();
        Self {
            element: div().id("select-value"),
            content: ValueContent::Automatic,
            placeholder: ValuePlaceholder::Text(placeholder),
            label_renderer: None,
            format_labels: None,
        }
    }
    /// Replaces the content shown when no registered value is selected.
    /// Explicit children, render_value and format_labels take precedence.
    pub fn placeholder_content(mut self, content: impl IntoElement) -> Self {
        self.placeholder = ValuePlaceholder::Content(content.into_any_element());
        self
    }

    /// Replaces Value content with the closest Select's typed selection.
    ///
    /// Single(None), empty Multiple selections and selection order are preserved.
    /// This replaces prior explicit children or renderers. Subsequent child or
    /// children calls replace the renderer; consecutive explicit children append.
    /// Explicit content, including an empty result, suppresses format_labels and
    /// automatic label or placeholder output regardless of formatter builder order.
    ///
    /// # Panics
    /// Panics if T differs from the closest Select's value type, or if this Value
    /// is outside that Select's trigger. It never reads an outer root's value.
    pub fn render_value<T: Clone + PartialEq + 'static, E: IntoElement>(
        mut self,
        build: impl FnOnce(&crate::Selection<T>) -> E + 'static,
    ) -> Self {
        self.content = ValueContent::Renderer(
            TypedValueRenderer {
                build: Box::new(move |value| build(value).into_any_element()),
            }
            .into_any_element(),
        );
        self
    }

    /// Formats labels in accepted selection order, including an empty selection.
    pub fn format_labels(
        mut self,
        format: impl Fn(&[SharedString]) -> SharedString + 'static,
    ) -> Self {
        self.format_labels = Some(Rc::new(format));
        self
    }
}
impl Styled for SelectValue {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for SelectValue {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(children);
    }
}
impl RenderOnce for SelectValue {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let context = window
            .element_context::<TextContext>()
            .expect("SelectValue must belong to a Select trigger")
            .clone();
        let measurement = context.measurement;
        let observed = measurement.clone();
        let present_label = |label: SharedString| match &self.label_renderer {
            Some(render) => render(label),
            None => label.into_any_element(),
        };
        let element = content_with_default(self.element, self.content.children(), || {
            match self.format_labels {
                Some(format) => present_label(format(&context.labels)),
                None => match context.text {
                    Some(text) => present_label(text),
                    None => match self.placeholder {
                        ValuePlaceholder::Text(label) => present_label(label),
                        ValuePlaceholder::Content(content) => content,
                    },
                },
            }
        });
        MeasuredElement {
            child: element
                .on_prepainted(move |bounds, window, _| {
                    observed
                        .window_bounds
                        .set(Some(window.element_to_window(bounds)))
                })
                .into_any_element(),
            measurement,
        }
    }
}

/// Decorative content adjacent to a SelectValue; defaults to a downward triangle.
/// Explicitly empty children suppress the default glyph.
#[derive(IntoElement)]
pub struct SelectIcon {
    element: Div,
    children: Option<Vec<AnyElement>>,
}
impl SelectIcon {
    pub fn new() -> Self {
        Self {
            element: div(),
            children: None,
        }
    }
}
impl Styled for SelectIcon {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for SelectIcon {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.get_or_insert_with(Vec::new).extend(children);
    }
}
impl RenderOnce for SelectIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        DecorativeElement {
            child: content_with_default(self.element, self.children, || "▼".into_any_element())
                .into_any_element(),
        }
    }
}

/// Shared popup geometry configured independently of the select's appearance.
pub struct SelectPositioner {
    pub(super) options: PopupPositionOptions,
    pub(super) align_item_with_trigger: bool,
}
impl SelectPositioner {
    pub fn new() -> Self {
        Self {
            align_item_with_trigger: true,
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
    pub fn side(mut self, side: PopupSide) -> Self {
        self.options.side = side;
        self
    }
    pub fn align_item_with_trigger(mut self, align: bool) -> Self {
        self.align_item_with_trigger = align;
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

/// The application-styled surface containing the select list.
pub struct SelectPopup {
    pub(super) element: Stateful<Div>,
    pub(super) min_anchor_width: Option<Pixels>,
}
impl SelectPopup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            element: div().id(id),
            min_anchor_width: None,
        }
    }
    /// Uses the measured anchor width plus this local offset as a minimum width.
    pub fn min_anchor_width(mut self, offset: Pixels) -> Self {
        assert!(
            f32::from(offset).is_finite(),
            "SelectPopup::min_anchor_width requires a finite offset, received {offset:?}"
        );
        self.min_anchor_width = Some(offset);
        self
    }

    /// Visually scales the popup surface without changing its layout size.
    pub fn scale(mut self, factor: f32) -> Self {
        self.element = self.element.scale(factor);
        self
    }
}
impl Styled for SelectPopup {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

/// The application-styled listbox containing registered SelectItems.
pub struct SelectList {
    pub(super) element: Stateful<Div>,
    pub(super) scroll_padding: Option<Edges<Pixels>>,
}
impl SelectList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            element: div().id(id),
            scroll_padding: None,
        }
    }
    pub fn scroll_padding(mut self, padding: Edges<Pixels>) -> Self {
        self.scroll_padding = Some(padding);
        self
    }
}
impl Styled for SelectList {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

/// Presentation for the upper edge of a scrollable option list.
pub struct SelectScrollUpArrow {
    pub(super) element: Stateful<Div>,
    pub(super) keep_mounted: bool,
    children: Option<Vec<AnyElement>>,
}
impl SelectScrollUpArrow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            element: div().id(id),
            keep_mounted: false,
            children: None,
        }
    }
    pub fn keep_mounted(mut self, keep_mounted: bool) -> Self {
        self.keep_mounted = keep_mounted;
        self
    }
    pub(super) fn into_parts(self) -> (Stateful<Div>, bool) {
        (
            content_with_default(self.element, self.children, || "▲".into_any_element()),
            self.keep_mounted,
        )
    }
}
impl Styled for SelectScrollUpArrow {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for SelectScrollUpArrow {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.get_or_insert_with(Vec::new).extend(children);
    }
}

/// Presentation for the lower edge of a scrollable option list.
pub struct SelectScrollDownArrow {
    pub(super) element: Stateful<Div>,
    pub(super) keep_mounted: bool,
    children: Option<Vec<AnyElement>>,
}
impl SelectScrollDownArrow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            element: div().id(id),
            keep_mounted: false,
            children: None,
        }
    }
    pub fn keep_mounted(mut self, keep_mounted: bool) -> Self {
        self.keep_mounted = keep_mounted;
        self
    }
    pub(super) fn into_parts(self) -> (Stateful<Div>, bool) {
        (
            content_with_default(self.element, self.children, || "▼".into_any_element()),
            self.keep_mounted,
        )
    }
}
impl Styled for SelectScrollDownArrow {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for SelectScrollDownArrow {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.get_or_insert_with(Vec::new).extend(children);
    }
}

fn content_with_default<E: ParentElement>(
    element: E,
    children: Option<Vec<AnyElement>>,
    default: impl FnOnce() -> AnyElement,
) -> E {
    match children {
        Some(children) => element.children(children),
        None => element.child(default()),
    }
}

/// A named, non-selectable group of registered options.
pub struct SelectGroup<T> {
    pub(super) id: ElementId,
    pub(super) element: Stateful<Div>,
    pub(super) label: Option<SelectGroupLabel>,
    pub(super) items: Vec<SelectItem<T>>,
}
impl<T> SelectGroup<T> {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            label: None,
            items: Vec::new(),
        }
    }
    pub fn label(mut self, label: SelectGroupLabel) -> Self {
        self.label = Some(label);
        self
    }
    pub fn item(mut self, item: SelectItem<T>) -> Self {
        self.items.push(item);
        self
    }
    pub fn clear_item(self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        self.item(SelectItem::clear(id, label))
    }
}
impl<T> Styled for SelectGroup<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

/// A group's semantic name and decorative caption.
/// Explicit children replace the visible text, including explicitly empty children.
/// The semantic group name always comes from the text passed to `new`.
pub struct SelectGroupLabel {
    pub(super) element: Stateful<Div>,
    text: SharedString,
    children: Option<Vec<AnyElement>>,
}
impl SelectGroupLabel {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            element: div().id("select-group-label"),
            text: text.into(),
            children: None,
        }
    }
    pub(super) fn into_parts(self) -> (AnyElement, SharedString) {
        let text = self.text;
        let element = content_with_default(self.element, self.children, || {
            text.clone().into_any_element()
        })
        .flex_none();
        (
            DecorativeElement {
                child: element.into_any_element(),
            }
            .into_any_element(),
            text,
        )
    }
}
impl ParentElement for SelectGroupLabel {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.get_or_insert_with(Vec::new).extend(children);
    }
}
impl Styled for SelectGroupLabel {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

/// A non-selectable boundary between option groups.
pub struct SelectSeparator {
    pub(super) id: ElementId,
    pub(super) element: crate::Separator,
}
impl SelectSeparator {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: crate::Separator::new(
                id.clone(),
                Orientation::Horizontal,
                crate::SeparatorKind::Semantic,
            ),
            id,
        }
    }
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        let style = self.element.style().clone();
        self.element =
            crate::Separator::new(self.id.clone(), orientation, crate::SeparatorKind::Semantic);
        self.element.style().refine(&style);
        self
    }
}
impl Styled for SelectSeparator {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

pub(super) enum SelectEntry<T> {
    Item(SelectItem<T>),
    Group(SelectGroup<T>),
    Separator(SelectSeparator),
}
impl<T> SelectEntry<T> {
    pub(super) fn id(&self) -> &ElementId {
        match self {
            Self::Item(item) => &item.id,
            Self::Group(group) => &group.id,
            Self::Separator(separator) => &separator.id,
        }
    }
    pub(super) fn items(&self) -> &[SelectItem<T>] {
        match self {
            Self::Item(item) => std::slice::from_ref(item),
            Self::Group(group) => &group.items,
            Self::Separator(_) => &[],
        }
    }
}

/// Presentation state available to an option's child content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectItemState {
    pub selected: bool,
    pub highlighted: bool,
    pub disabled: bool,
}

#[derive(IntoElement)]
struct StatefulItemChild {
    build: Box<dyn FnOnce(SelectItemState) -> AnyElement>,
}
impl RenderOnce for StatefulItemChild {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let state = *window
            .element_context::<SelectItemState>()
            .expect("stateful select content requires its SelectItem scope");
        (self.build)(state)
    }
}

/// An option's value, searchable label, and application-owned presentation.
pub struct SelectItem<T> {
    pub(super) has_content: bool,
    pub(super) icon: Option<super::presentation::IconRenderer>,
    pub(super) id: ElementId,
    pub(super) value: Option<T>,
    pub(super) label: SharedString,
    pub(super) control: Pressable,
    pub(super) focus_style: Option<StyleRefinement>,
    pub(super) selected_style: Option<StyleRefinement>,
    pub(super) highlighted_style: Option<StyleRefinement>,
    pub(super) transition: Option<gpui::StyleTransition>,
}
impl<T> SelectItem<T> {
    pub fn new(id: impl Into<ElementId>, value: T, label: impl Into<SharedString>) -> Self {
        Self::with_value(id.into(), Some(value), label.into())
    }
    /// A single-selection option that requests the unselected value.
    pub fn clear(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::with_value(id.into(), None, label.into())
    }
    pub(super) fn with_value(id: ElementId, value: Option<T>, label: SharedString) -> Self {
        Self {
            control: Pressable::new(id.clone()),
            has_content: false,
            icon: None,
            id,
            value,
            label: label.into(),
            focus_style: None,
            selected_style: None,
            highlighted_style: None,
            transition: None,
        }
    }
    /// Supplies a fresh decorative leading icon for the native default option content.
    pub fn icon(
        mut self,
        render: impl Fn(&super::SelectIconPresentation, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.icon = Some(Rc::new(render));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }
    /// Appends content built from this option's current presentation state.
    pub fn child_with_state<E: IntoElement>(
        mut self,
        build: impl FnOnce(SelectItemState) -> E + 'static,
    ) -> Self {
        self.has_content = true;
        self.control.extend([StatefulItemChild {
            build: Box::new(move |state| build(state).into_any_element()),
        }
        .into_any_element()]);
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
        self.focus_style = Some(style(StyleRefinement::default()));
        self
    }
    pub fn selected(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.selected_style = Some(style(StyleRefinement::default()));
        self
    }
    pub fn highlighted(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.highlighted_style = Some(style(StyleRefinement::default()));
        self
    }
    pub fn disabled_style(
        mut self,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.control.disabled_style = Some(style(StyleRefinement::default()));
        self
    }
}
impl<T> Styled for SelectItem<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl<T> ParentElement for SelectItem<T> {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.has_content = true;
        self.control.extend(children);
    }
}

/// Displays the registered option label unless children are explicitly supplied.
/// Explicitly empty children suppress the displayed label without changing its semantics.
pub struct SelectItemText {
    element: Stateful<Div>,
    children: Option<Vec<AnyElement>>,
}
impl SelectItemText {
    pub fn new() -> Self {
        Self {
            element: div().id("select-item-text"),
            children: None,
        }
    }
}
impl IntoElement for SelectItemText {
    type Element = gpui::ViewElement<Self>;
    fn into_element(self) -> Self::Element {
        gpui::ViewElement::new(self)
    }
}
impl Styled for SelectItemText {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for SelectItemText {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.get_or_insert_with(Vec::new).extend(children);
    }
}
impl RenderOnce for SelectItemText {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let context = item_text_context(window, "SelectItemText").clone();
        let element = content_with_default(self.element, self.children, || {
            context
                .text
                .expect("SelectItemText requires a registered label")
                .into_any_element()
        });
        let measurement = context.measurement;
        let observed = measurement.clone();
        MeasuredElement {
            child: element
                .on_prepainted(move |bounds, window, _| {
                    observed
                        .window_bounds
                        .set(Some(window.element_to_window(bounds)))
                })
                .into_any_element(),
            measurement,
        }
    }
}

/// Decorative content for the selected option; defaults to a check mark.
/// Explicitly empty children suppress the default glyph.
#[derive(IntoElement)]
pub struct SelectItemIndicator {
    element: Div,
    children: Option<Vec<AnyElement>>,
    keep_mounted: bool,
}
impl SelectItemIndicator {
    pub fn new() -> Self {
        Self {
            element: div(),
            children: None,
            keep_mounted: false,
        }
    }
    /// Keeps the decorative content mounted while unselected.
    /// This does not hide it; selection-dependent visibility belongs to the caller's styles.
    pub fn keep_mounted(mut self, keep_mounted: bool) -> Self {
        self.keep_mounted = keep_mounted;
        self
    }
}
impl Styled for SelectItemIndicator {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for SelectItemIndicator {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.get_or_insert_with(Vec::new).extend(children);
    }
}
impl RenderOnce for SelectItemIndicator {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let selected = item_text_context(window, "SelectItemIndicator").selected;
        if selected || self.keep_mounted {
            DecorativeElement {
                child: content_with_default(self.element, self.children, || {
                    "✔️".into_any_element()
                })
                .into_any_element(),
            }
            .into_any_element()
        } else {
            gpui::Empty.into_any_element()
        }
    }
}

/// Delegates the same layout box while excluding decorative descendants from accessibility.
/// Draws decorative content without exposing its subtree to accessibility clients.
pub struct DecorativeElement {
    child: AnyElement,
}
impl DecorativeElement {
    pub fn new(child: impl IntoElement) -> Self {
        Self {
            child: child.into_any_element(),
        }
    }
}
impl IntoElement for DecorativeElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for DecorativeElement {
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
        (
            window.with_a11y_hidden_content(|window| self.child.request_layout(window, cx)),
            (),
        )
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_a11y_hidden_content(|window| self.child.prepaint(window, cx));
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
        window.with_a11y_hidden_content(|window| self.child.paint(window, cx));
    }
}

pub(super) fn item_text_scope(
    context: TextContext,
    child: impl IntoElement,
) -> ElementContextScope<ItemTextContext> {
    ElementContextScope::new(ItemTextContext(context), child)
}

pub(super) fn text_scope(
    context: TextContext,
    child: impl IntoElement,
) -> ElementContextScope<TextContext> {
    ElementContextScope::new(context, child)
}

/// Records the real child's layout identity without adding a layout box.
pub(super) struct MeasuredElement {
    pub(super) child: AnyElement,
    pub(super) measurement: Rc<TextMeasurement>,
}
impl IntoElement for MeasuredElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for MeasuredElement {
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
        let layout = self.child.request_layout(window, cx);
        self.measurement.layout_id.set(Some(layout));
        (layout, ())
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
        self.measurement
            .window_bounds
            .set(Some(window.element_to_window(bounds)));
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

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, FontRun, PlatformTextSystem, Render, TestAppContext};
    use std::cell::RefCell;

    #[derive(Clone, Copy)]
    enum DisplayMode {
        Default,
        RichPlaceholder,
        Formatted,
        Explicit,
        ExplicitEmpty,
    }
    struct ValueFixture {
        text: Option<SharedString>,
        labels: Rc<[SharedString]>,
        mode: DisplayMode,
        measurement: Rc<TextMeasurement>,
        formatted_inputs: Rc<RefCell<Vec<Vec<SharedString>>>>,
    }
    impl Render for ValueFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut value = SelectValue::new("Placeholder")
                .font_family(".SystemUIFont")
                .text_size(px(16.));
            if matches!(self.mode, DisplayMode::RichPlaceholder) {
                value = value.placeholder_content(div().w(px(64.)).h(px(38.)));
            }
            if matches!(
                self.mode,
                DisplayMode::Formatted | DisplayMode::Explicit | DisplayMode::ExplicitEmpty
            ) {
                let inputs = self.formatted_inputs.clone();
                value = value.format_labels(move |labels| {
                    inputs.borrow_mut().push(labels.to_vec());
                    if labels.is_empty() {
                        "Empty custom".into()
                    } else {
                        labels
                            .iter()
                            .map(|label| label.as_ref())
                            .collect::<Vec<_>>()
                            .join("|")
                            .into()
                    }
                });
            }
            if let DisplayMode::Explicit = self.mode {
                value = value.child(
                    div()
                        .w(px(64.))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().h(px(20.)))
                        .child(div().h(px(16.))),
                );
            }
            if let DisplayMode::ExplicitEmpty = self.mode {
                value = value.children(Vec::<AnyElement>::new());
            }
            div().flex().items_start().child(text_scope(
                TextContext {
                    text: self.text.clone(),
                    labels: self.labels.clone(),
                    selected: !self.labels.is_empty(),
                    measurement: self.measurement.clone(),
                },
                value,
            ))
        }
    }
    #[derive(Clone, Copy)]
    enum ItemTextContent {
        Omitted,
        Empty,
        Custom,
    }
    struct ItemTextFixture {
        content: ItemTextContent,
        measurement: Rc<TextMeasurement>,
    }
    impl Render for ItemTextFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let text = SelectItemText::new()
                .font_family(".SystemUIFont")
                .text_size(px(16.));
            let text = match self.content {
                ItemTextContent::Omitted => text,
                ItemTextContent::Empty => text.children(Vec::<AnyElement>::new()),
                ItemTextContent::Custom => text.child(div().w(px(37.)).h(px(19.))),
            };
            div().flex().items_start().child(item_text_scope(
                TextContext {
                    text: Some("Registered option".into()),
                    labels: Rc::from([SharedString::from("Registered option")]),
                    selected: false,
                    measurement: self.measurement.clone(),
                },
                text,
            ))
        }
    }
    #[gpui::test]
    fn item_text_distinguishes_omitted_custom_and_explicit_empty_content(cx: &mut TestAppContext) {
        let measurement = Rc::new(TextMeasurement::new());
        let (view, cx) = cx.add_window_view(|_, _| ItemTextFixture {
            content: ItemTextContent::Omitted,
            measurement: measurement.clone(),
        });
        for (content, expected) in [
            (
                ItemTextContent::Omitted,
                expected_width("Registered option"),
            ),
            (ItemTextContent::Custom, px(37.)),
            (ItemTextContent::Empty, px(0.)),
            (
                ItemTextContent::Omitted,
                expected_width("Registered option"),
            ),
        ] {
            view.update(cx, |view, cx| {
                view.content = content;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let bounds = measurement
                .window_bounds
                .get()
                .expect("real item text bounds");
            assert_eq!(bounds.size.width, expected);
            assert!(measurement.layout_id.get().is_some());
        }
    }
    #[derive(Clone, Copy)]
    enum DecorationPart {
        Icon,
        SelectedIndicator,
        UnselectedIndicator,
    }
    #[derive(Clone, Copy)]
    enum DecorationContent {
        Default,
        Custom,
        Empty,
    }
    struct DecorationFixture {
        part: DecorationPart,
        content: DecorationContent,
        keep_mounted: bool,
        bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    }
    impl Render for DecorationFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let child = match self.part {
                DecorationPart::Icon => {
                    let icon = SelectIcon::new();
                    match self.content {
                        DecorationContent::Default => icon,
                        DecorationContent::Custom => icon.child(div().w(px(37.)).h(px(19.))),
                        DecorationContent::Empty => icon.children(Vec::<AnyElement>::new()),
                    }
                    .into_any_element()
                }
                DecorationPart::SelectedIndicator | DecorationPart::UnselectedIndicator => {
                    let indicator = SelectItemIndicator::new().keep_mounted(self.keep_mounted);
                    let indicator = match self.content {
                        DecorationContent::Default => indicator,
                        DecorationContent::Custom => indicator.child(div().w(px(37.)).h(px(19.))),
                        DecorationContent::Empty => indicator.children(Vec::<AnyElement>::new()),
                    };
                    item_text_scope(
                        TextContext {
                            text: Some("Registered".into()),
                            labels: Rc::from([SharedString::from("Registered")]),
                            selected: matches!(self.part, DecorationPart::SelectedIndicator),
                            measurement: Rc::new(TextMeasurement::new()),
                        },
                        indicator,
                    )
                    .into_any_element()
                }
            };
            let observed = self.bounds.clone();
            div()
                .flex()
                .items_start()
                .font_family(".SystemUIFont")
                .text_size(px(16.))
                .child(
                    div()
                        .id("decoration")
                        .child(child)
                        .on_prepainted(move |bounds, _, _| observed.set(Some(bounds))),
                )
        }
    }
    #[gpui::test]
    fn decorative_parts_distinguish_default_custom_and_explicit_empty_content(
        cx: &mut TestAppContext,
    ) {
        let bounds = Rc::new(Cell::new(None));
        let (view, cx) = cx.add_window_view(|_, _| DecorationFixture {
            part: DecorationPart::Icon,
            content: DecorationContent::Default,
            keep_mounted: false,
            bounds: bounds.clone(),
        });
        for keep_mounted in [false, true] {
            for part in [
                DecorationPart::Icon,
                DecorationPart::SelectedIndicator,
                DecorationPart::UnselectedIndicator,
            ] {
                for content in [
                    DecorationContent::Default,
                    DecorationContent::Custom,
                    DecorationContent::Empty,
                ] {
                    view.update(cx, |view, cx| {
                        view.part = part;
                        view.content = content;
                        view.keep_mounted = keep_mounted;
                        cx.notify();
                    });
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    let expected = match (part, content) {
                        (_, DecorationContent::Empty) => px(0.),
                        (DecorationPart::UnselectedIndicator, _) if !keep_mounted => px(0.),
                        (_, DecorationContent::Custom) => px(37.),
                        (DecorationPart::Icon, DecorationContent::Default) => expected_width("▼"),
                        (
                            DecorationPart::SelectedIndicator | DecorationPart::UnselectedIndicator,
                            DecorationContent::Default,
                        ) => expected_width("✔️"),
                    };
                    assert_eq!(
                        bounds.get().expect("actual decoration layout").size.width,
                        expected
                    );
                }
            }
        }
    }
    struct GroupCaptionFixture {
        content: DecorationContent,
        bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
        semantic: Rc<RefCell<SharedString>>,
    }
    impl Render for GroupCaptionFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let label = SelectGroupLabel::new("Semantic caption");
            let label = match self.content {
                DecorationContent::Default => label,
                DecorationContent::Custom => label.child(div().w(px(37.)).h(px(19.))),
                DecorationContent::Empty => label.children(Vec::<AnyElement>::new()),
            };
            let (caption, semantic) = label.into_parts();
            *self.semantic.borrow_mut() = semantic;
            let observed = self.bounds.clone();
            div()
                .flex()
                .items_start()
                .font_family(".SystemUIFont")
                .text_size(px(16.))
                .child(
                    div()
                        .id("caption-box")
                        .child(caption)
                        .on_prepainted(move |bounds, _, _| observed.set(Some(bounds))),
                )
        }
    }
    #[gpui::test]
    fn group_caption_distinguishes_default_rich_and_empty_without_changing_its_semantic_name(
        cx: &mut TestAppContext,
    ) {
        let bounds = Rc::new(Cell::new(None));
        let semantic = Rc::new(RefCell::new(SharedString::from("")));
        let (view, cx) = cx.add_window_view(|_, _| GroupCaptionFixture {
            content: DecorationContent::Default,
            bounds: bounds.clone(),
            semantic: semantic.clone(),
        });
        for (content, width) in [
            (
                DecorationContent::Default,
                expected_width("Semantic caption"),
            ),
            (DecorationContent::Custom, px(37.)),
            (DecorationContent::Empty, px(0.)),
            (
                DecorationContent::Default,
                expected_width("Semantic caption"),
            ),
        ] {
            view.update(cx, |view, cx| {
                view.content = content;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(
                bounds.get().expect("same caption layout box").size.width,
                width
            );
            assert_eq!(&*semantic.borrow(), "Semantic caption");
        }
    }
    fn expected_width(text: &str) -> Pixels {
        let system = gpui::NoopTextSystem;
        let font_id = system.font_id(&gpui::font(".SystemUIFont")).unwrap();
        system
            .layout_line(
                text,
                px(16.),
                &[FontRun {
                    len: text.len(),
                    font_id,
                }],
            )
            .width
            .ceil()
    }
    #[gpui::test]
    fn explicit_value_content_replaces_automatic_text_and_preserves_measurement(
        cx: &mut TestAppContext,
    ) {
        let measurement = Rc::new(TextMeasurement::new());
        let formatted_inputs = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view(|_, _| ValueFixture {
            text: Some("Registered text".into()),
            labels: Rc::from([SharedString::from("Registered text")]),
            mode: DisplayMode::Explicit,
            measurement: measurement.clone(),
            formatted_inputs: formatted_inputs.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            formatted_inputs.borrow().is_empty(),
            "explicit children must not call the text formatter"
        );
        let bounds = measurement
            .window_bounds
            .get()
            .expect("actual value content must be measured");
        assert_eq!(bounds.size, gpui::size(px(64.), px(38.)));
        assert!(measurement.layout_id.get().is_some());
    }

    #[gpui::test]
    fn explicit_empty_value_content_suppresses_all_automatic_text(cx: &mut TestAppContext) {
        let measurement = Rc::new(TextMeasurement::new());
        let formatted_inputs = Rc::new(RefCell::new(Vec::new()));
        let (view, cx) = cx.add_window_view(|_, _| ValueFixture {
            text: None,
            labels: Rc::from([]),
            mode: DisplayMode::ExplicitEmpty,
            measurement: measurement.clone(),
            formatted_inputs: formatted_inputs.clone(),
        });
        for text in [None, Some(SharedString::from("Registered text"))] {
            view.update(cx, |view, cx| {
                view.text = text;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(formatted_inputs.borrow().is_empty());
            assert_eq!(
                measurement.window_bounds.get().unwrap().size,
                gpui::size(px(0.), px(0.))
            );
            assert!(measurement.layout_id.get().is_some());
        }
    }

    #[gpui::test]
    fn value_formatter_renders_empty_and_ordered_labels_before_placeholder(
        cx: &mut TestAppContext,
    ) {
        let measurement = Rc::new(TextMeasurement::new());
        let inputs = Rc::new(RefCell::new(Vec::new()));
        let (view, cx) = cx.add_window_view(|_, _| ValueFixture {
            text: None,
            labels: Rc::from([]),
            mode: DisplayMode::Formatted,
            measurement: measurement.clone(),
            formatted_inputs: inputs.clone(),
        });
        for (labels, text, expected) in [
            (vec![], None, "Empty custom"),
            (
                vec!["Beta".into(), "Alpha".into()],
                Some("Default text".into()),
                "Beta|Alpha",
            ),
        ] {
            view.update(cx, |view, cx| {
                view.labels = labels.clone().into();
                view.text = text;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(inputs.borrow().last(), Some(&labels));
            assert_eq!(
                measurement.window_bounds.get().unwrap().size.width,
                expected_width(expected)
            );
        }
    }
    #[gpui::test]
    fn value_without_formatter_renders_placeholder_or_registered_text(cx: &mut TestAppContext) {
        let measurement = Rc::new(TextMeasurement::new());
        let (view, cx) = cx.add_window_view(|_, _| ValueFixture {
            text: None,
            labels: Rc::from([]),
            mode: DisplayMode::Default,
            measurement: measurement.clone(),
            formatted_inputs: Rc::new(RefCell::new(Vec::new())),
        });
        for (text, expected) in [
            (None, "Placeholder"),
            (Some("Selected text".into()), "Selected text"),
        ] {
            view.update(cx, |view, cx| {
                view.text = text;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(
                measurement.window_bounds.get().unwrap().size.width,
                expected_width(expected)
            );
        }
    }
    #[gpui::test]
    fn arbitrary_placeholder_uses_the_original_value_measurement(cx: &mut TestAppContext) {
        let measurement = Rc::new(TextMeasurement::new());
        let (view, cx) = cx.add_window_view(|_, _| ValueFixture {
            text: None,
            labels: Rc::from([]),
            mode: DisplayMode::RichPlaceholder,
            measurement: measurement.clone(),
            formatted_inputs: Rc::default(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            measurement
                .window_bounds
                .get()
                .expect("measured rich placeholder")
                .size,
            gpui::size(px(64.), px(38.))
        );
        assert!(measurement.layout_id.get().is_some());
        view.update(cx, |view, cx| {
            view.text = Some("Registered text".into());
            view.labels = Rc::from(["Registered text".into()]);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            measurement
                .window_bounds
                .get()
                .expect("measured selected label")
                .size
                .width,
            expected_width("Registered text")
        );
        assert!(measurement.layout_id.get().is_some());
        view.update(cx, |view, cx| {
            view.text = Some("".into());
            view.labels = Rc::from(["".into()]);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            measurement
                .window_bounds
                .get()
                .expect("empty registered label")
                .size
                .width,
            px(0.),
            "a selected empty label must not display the placeholder"
        );
        view.update(cx, |view, cx| {
            view.text = None;
            view.labels = Rc::from([]);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            measurement
                .window_bounds
                .get()
                .expect("returned placeholder")
                .size,
            gpui::size(px(64.), px(38.))
        );
    }

    #[derive(Default)]
    struct PlaceholderCounts {
        render: Cell<usize>,
        prepaint: Cell<usize>,
        paint: Cell<usize>,
    }
    #[derive(IntoElement)]
    struct PlaceholderProbe {
        counts: Rc<PlaceholderCounts>,
    }
    impl RenderOnce for PlaceholderProbe {
        fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
            self.counts.render.set(self.counts.render.get() + 1);
            let prepaint = self.counts.clone();
            let paint = self.counts;
            div().w(px(64.)).h(px(38.)).child(
                gpui::canvas(
                    move |_, _, _| prepaint.prepaint.set(prepaint.prepaint.get() + 1),
                    move |_, _, _, _| paint.paint.set(paint.paint.get() + 1),
                )
                .size_full(),
            )
        }
    }
    #[derive(Clone, Copy)]
    enum PlaceholderChoice {
        Automatic,
        Formatted,
        Explicit,
        ExplicitEmpty,
        RendererEmpty,
    }
    struct PlaceholderPriorityFixture {
        text: Option<SharedString>,
        choice: PlaceholderChoice,
        placeholder_last: bool,
        counts: Rc<PlaceholderCounts>,
        formatter_calls: Rc<Cell<usize>>,
        measurement: Rc<TextMeasurement>,
    }
    fn with_tracked_placeholder(value: SelectValue, counts: Rc<PlaceholderCounts>) -> SelectValue {
        value.placeholder_content(PlaceholderProbe { counts })
    }
    impl Render for PlaceholderPriorityFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut value = SelectValue::new("Text placeholder")
                .font_family(".SystemUIFont")
                .text_size(px(16.));
            if !self.placeholder_last {
                value = with_tracked_placeholder(value, self.counts.clone());
            }
            if !matches!(self.choice, PlaceholderChoice::Automatic) {
                let calls = self.formatter_calls.clone();
                value = value.format_labels(move |_| {
                    calls.set(calls.get() + 1);
                    "Formatted".into()
                });
            }
            value = match self.choice {
                PlaceholderChoice::Automatic | PlaceholderChoice::Formatted => value,
                PlaceholderChoice::Explicit => value.child(div().w(px(11.)).h(px(8.))),
                PlaceholderChoice::ExplicitEmpty => value.children(Vec::<AnyElement>::new()),
                PlaceholderChoice::RendererEmpty => value.render_value::<u8, _>(|_| gpui::Empty),
            };
            if self.placeholder_last {
                value = with_tracked_placeholder(value, self.counts.clone());
            }
            let owner =
                ValueOwner::new::<u8>(cx.entity().entity_id(), "placeholder-priority".into());
            let labels: Rc<[SharedString]> = match &self.text {
                Some(text) => vec![text.clone()].into(),
                None => Rc::from([]),
            };
            let selection = if self.text.is_some() {
                crate::Selection::Single(Some(1u8))
            } else {
                crate::Selection::Single(None)
            };
            ElementContextScope::new(
                owner,
                ElementContextScope::new(
                    ValueContext {
                        owner: cx.entity().entity_id(),
                        value: Rc::new(selection),
                    },
                    div().flex().items_start().child(text_scope(
                        TextContext {
                            text: self.text.clone(),
                            labels,
                            selected: self.text.is_some(),
                            measurement: self.measurement.clone(),
                        },
                        value,
                    )),
                ),
            )
        }
    }
    #[gpui::test]
    fn arbitrary_placeholder_respects_explicit_empty_renderer_and_formatter_in_both_builder_orders(
        cx: &mut TestAppContext,
    ) {
        for placeholder_last in [false, true] {
            for choice in [
                PlaceholderChoice::Automatic,
                PlaceholderChoice::Formatted,
                PlaceholderChoice::Explicit,
                PlaceholderChoice::ExplicitEmpty,
                PlaceholderChoice::RendererEmpty,
            ] {
                for text in [
                    None,
                    Some(SharedString::from("Registered")),
                    Some(SharedString::from("")),
                ] {
                    let counts = Rc::new(PlaceholderCounts::default());
                    let calls = Rc::new(Cell::new(0));
                    let measurement = Rc::new(TextMeasurement::new());
                    let (_, cx) = cx.add_window_view({
                        let counts = counts.clone();
                        let formatter_calls = calls.clone();
                        let measurement = measurement.clone();
                        let text = text.clone();
                        move |_, _| PlaceholderPriorityFixture {
                            text,
                            choice,
                            placeholder_last,
                            counts,
                            formatter_calls,
                            measurement,
                        }
                    });
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    let shown = text.is_none() && matches!(choice, PlaceholderChoice::Automatic);
                    for count in [
                        counts.render.get(),
                        counts.prepaint.get(),
                        counts.paint.get(),
                    ] {
                        if shown {
                            assert!(count > 0);
                        } else {
                            assert_eq!(
                                count, 0,
                                "unused placeholder must not enter layout/prepaint/paint; its construction is intentionally eager"
                            );
                        }
                    }
                    if matches!(choice, PlaceholderChoice::Formatted) {
                        assert!(calls.get() > 0);
                    } else {
                        assert_eq!(calls.get(), 0);
                    }
                    let width = match choice {
                        PlaceholderChoice::Automatic => text
                            .as_ref()
                            .map(|text| expected_width(text))
                            .unwrap_or(px(64.)),
                        PlaceholderChoice::Formatted => expected_width("Formatted"),
                        PlaceholderChoice::Explicit => px(11.),
                        PlaceholderChoice::ExplicitEmpty | PlaceholderChoice::RendererEmpty => {
                            px(0.)
                        }
                    };
                    assert_eq!(
                        measurement
                            .window_bounds
                            .get()
                            .expect("measured Value")
                            .size
                            .width,
                        width
                    );
                }
            }
        }
    }

    struct ArrowContentFixture;
    impl Render for ArrowContentFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (up, up_kept) = SelectScrollUpArrow::new("default-up")
                .keep_mounted(true)
                .into_parts();
            let (down, down_kept) = SelectScrollDownArrow::new("default-down").into_parts();
            assert!(up_kept);
            assert!(!down_kept);
            let (custom_up, _) = SelectScrollUpArrow::new("custom-up")
                .child("Custom")
                .into_parts();
            let (custom_down, _) = SelectScrollDownArrow::new("custom-down")
                .child("Custom")
                .into_parts();
            let (empty_up, _) = SelectScrollUpArrow::new("empty-up")
                .children(Vec::<AnyElement>::new())
                .into_parts();
            let (empty_down, _) = SelectScrollDownArrow::new("empty-down")
                .children(Vec::<AnyElement>::new())
                .into_parts();
            div()
                .flex()
                .flex_col()
                .items_start()
                .font_family(".SystemUIFont")
                .text_size(px(16.))
                .child(up.debug_selector(|| "default-up".into()))
                .child(down.debug_selector(|| "default-down".into()))
                .child(custom_up.debug_selector(|| "custom-up".into()))
                .child(custom_down.debug_selector(|| "custom-down".into()))
                .child(empty_up.debug_selector(|| "empty-up".into()))
                .child(empty_down.debug_selector(|| "empty-down".into()))
        }
    }
    #[gpui::test]
    fn scroll_arrow_content_uses_defaults_only_when_children_are_unspecified(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = cx.add_window_view(|_, _| ArrowContentFixture);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for (selector, text) in [
            ("default-up", "▲"),
            ("default-down", "▼"),
            ("custom-up", "Custom"),
            ("custom-down", "Custom"),
        ] {
            assert_eq!(
                cx.debug_bounds(selector)
                    .expect("arrow content bounds")
                    .size
                    .width,
                expected_width(text),
                "arrow content for {selector}"
            );
        }
        for selector in ["empty-up", "empty-down"] {
            assert_eq!(
                cx.debug_bounds(selector)
                    .expect("empty arrow bounds")
                    .size
                    .width,
                px(0.),
                "explicit empty children suppress default arrow content"
            );
        }
    }
    struct PresentedValueFixture {
        text: Option<SharedString>,
        mode: DisplayMode,
        calls: Rc<RefCell<Vec<SharedString>>>,
        measurement: Rc<TextMeasurement>,
    }
    impl Render for PresentedValueFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let calls = self.calls.clone();
            let mut value = SelectValue::new("Placeholder");
            value.label_renderer = Some(Rc::new(move |label| {
                calls.borrow_mut().push(label);
                div().w(px(64.)).h(px(38.)).into_any_element()
            }));
            value = match self.mode {
                DisplayMode::Default => value,
                DisplayMode::Formatted => value.format_labels(|_| "Formatted".into()),
                DisplayMode::RichPlaceholder => value.placeholder_content(div().size(px(11.))),
                DisplayMode::Explicit => value.child(div().size(px(13.))),
                DisplayMode::ExplicitEmpty => value.children(Vec::<AnyElement>::new()),
            };
            div().flex().items_start().child(text_scope(
                TextContext {
                    text: self.text.clone(),
                    labels: Rc::from([]),
                    selected: self.text.is_some(),
                    measurement: self.measurement.clone(),
                },
                value,
            ))
        }
    }
    #[gpui::test]
    fn label_presentation_preserves_native_text_resolution_and_explicit_content(
        cx: &mut TestAppContext,
    ) {
        for (mode, text, expected, size) in [
            (
                DisplayMode::Default,
                None,
                Some("Placeholder"),
                gpui::size(px(64.), px(38.)),
            ),
            (
                DisplayMode::Default,
                Some("Selected"),
                Some("Selected"),
                gpui::size(px(64.), px(38.)),
            ),
            (
                DisplayMode::Default,
                Some(""),
                Some(""),
                gpui::size(px(64.), px(38.)),
            ),
            (
                DisplayMode::Formatted,
                None,
                Some("Formatted"),
                gpui::size(px(64.), px(38.)),
            ),
            (
                DisplayMode::RichPlaceholder,
                None,
                None,
                gpui::size(px(11.), px(11.)),
            ),
            (
                DisplayMode::Explicit,
                Some("Selected"),
                None,
                gpui::size(px(13.), px(13.)),
            ),
            (
                DisplayMode::ExplicitEmpty,
                Some("Selected"),
                None,
                gpui::size(px(0.), px(0.)),
            ),
        ] {
            let calls = Rc::new(RefCell::new(Vec::new()));
            let measurement = Rc::new(TextMeasurement::new());
            let (_, window) = cx.add_window_view(|_, _| PresentedValueFixture {
                mode,
                text: text.map(SharedString::from),
                calls: calls.clone(),
                measurement: measurement.clone(),
            });
            window.update(|window, cx| window.draw(cx).clear(cx));
            if let Some(expected) = expected {
                assert!(!calls.borrow().is_empty());
                assert!(
                    calls
                        .borrow()
                        .iter()
                        .all(|label| label.as_ref() == expected)
                );
            } else {
                assert!(calls.borrow().is_empty());
            }
            assert_eq!(measurement.window_bounds.get().unwrap().size, size);
        }
    }
}

#[derive(IntoElement)]
pub(super) struct PresentedIcon {
    render: super::presentation::IconRenderer,
    style: StyleRefinement,
}
impl PresentedIcon {
    pub(super) fn new(render: super::presentation::IconRenderer, style: StyleRefinement) -> Self {
        Self { render, style }
    }
}
impl RenderOnce for PresentedIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let facts = window
            .element_context::<super::SelectIconPresentation>()
            .expect("Select icon requires its native part scope")
            .clone();
        let mut container = div();
        container.style().refine(&self.style);
        crate::popup::InertContent {
            child: container
                .child((self.render)(&facts, window, cx))
                .into_any_element(),
        }
    }
}
