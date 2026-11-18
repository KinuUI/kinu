//! Presentation-independent controls for Kinu applications.
#[cfg(feature = "text-view")]
pub mod text_view;
#[cfg(feature = "text-view")]
pub use text_view::{TextView,TextViewState,TextViewAppearance,TextViewTextAppearance,TextViewDocument,TextViewFormat,TextViewAlignment,TextViewNode,TextViewNodeKind,TextViewLink,TextViewParseError};
mod tree;
pub use tree::{Tree, TreeState, TreeItem, TreeEntry, TreeRowFacts, TreeVisibleRow, TreeListFacts, TreeEvent, TreeError};

#[cfg(feature = "syntax")]
pub mod syntax;
pub mod document_host;
mod code_block;
pub use code_block::{CodeBlock, CodeBlockState, CodeBlockFacts, CodeBlockLineVariant};
#[cfg(feature = "editor-core")]
pub mod editor_core;
#[cfg(feature = "block-editor")]
pub mod block_editor;
#[cfg(feature = "editor")]
mod editor;
#[cfg(feature = "editor")]
pub use editor::{BoundEditorState, EditorBindingError, EditorDocumentHost, EditorSession, EditorSourceCommand};
#[cfg(feature = "editor")]
pub use editor::{Editor, EditorState, EditorAppearance, EditorEvent, EditorTabSize, EditorSearchState, EditorSearchError, EditorSearchPart, EditorFoldRange, EditorFoldIndicatorState, EditorFoldIndicatorRenderer, EditorTextDecoration, EditorDecorationCollection, EditorAnnotationError, EditorDiagnostic, EditorDiagnosticSeverity, EditorDiagnosticColors, EditorDiagnosticHover, EditorCompletionProvider, EditorCompletionState, EditorDefinitionProvider, EditorHoverProvider, EditorHoverState, EditorLanguageProviders, EditorProviderEvent, EditorProviderFailure, EditorProviderRequest, EditorAffordanceAppearance, EditorContextMenu, EditorContextMenuCapabilities, EditorCodeActionProvider, EditorCodeActionItem, EditorCodeActionState, EditorSemanticTokensProvider, EditorSemanticToken, EditorDocumentColorsProvider, EditorDocumentColor};
#[cfg(feature = "editor")]
pub use editor::protocol as editor_protocol;
pub mod table;
pub use table::{DataTable, Table, TableColumn, TableColumnWidth, TableRow, TableEmpty, TableAppearance, TableFacts, TableRowFacts, TablePresentation};
mod sidebar;
pub use sidebar::{Sidebar, SidebarState, SidebarFacts, SidebarSide, SidebarCollapse, SidebarPeek, SidebarShortcut, SidebarActions, SidebarAppearance, SidebarMotion, SidebarMobileFocus, SidebarPanelKind, SidebarChange, SidebarChangeReason, SidebarMenu, SidebarMenuItem, SidebarMenuSuffixSpacing, SidebarMenuDisplay, SidebarMenuNavigation, SidebarMenuRowTooltipOwner, SidebarMenuRowFacts, SidebarMenuRowPresentation, SidebarMenuListPresentation, SidebarMenuPresentation};
mod switch_drag;
pub use switch_drag::{SwitchDrag, SwitchDragEvent, SwitchDragPhase, SwitchPointerKind};
mod autocomplete;
pub use autocomplete::{
    Autocomplete, AutocompleteItem, AutocompleteItemState, AutocompleteOpenChangeReason,
    AutocompleteValueChangeReason,
};
mod combobox;
mod breadcrumb;
pub use breadcrumb::{Breadcrumb, BreadcrumbParts, BreadcrumbLabel, BreadcrumbLabelHandle};
mod banner;
pub use banner::{Banner, BannerAction, BannerActionPresentation, BannerActionPriority, BannerAppearance, BannerMotion, BannerPlacement};
pub use combobox::{
    ComboboxEmptyReason,
    ComboboxActionAppearance, ComboboxChipMotion,
    ComboboxCustomValues, ComboboxListLayers, ComboboxListPresentation,
    ComboboxPartsPresentation, ComboboxControlPresentation, ComboboxGlyphPresentation,
    ComboboxAppearance, ComboboxControlAppearance, ComboboxControlState, ComboboxGlyph,
    Combobox, ComboboxItem, ComboboxItemState, ComboboxOpenChangeReason, ComboboxQueryChangeReason,
    ComboboxValueChangeReason,
};
mod preview_card;
pub use preview_card::{PreviewCard, PreviewCardOpenChangeReason};
mod drawer;
pub use drawer::{Drawer, DrawerEdge, DrawerOpenChangeReason, DrawerSnapPoint, DrawerSnapMode};
mod menu;
pub use menu::{
    MenuIconPresentation, MenuListLayers, MenuListPresentation, MenuPartsPresentation, MenuRowPresentation,
    Menu, MenuAppearance, MenuChoice, MenuChoiceState, MenuChoices, MenuGroup, MenuGroupLabelState,
    MenuIndicatorKind, MenuIndicatorPlacement, MenuItem, MenuItemState,
    MenuOpenChangeReason, MenuRowAppearance, MenuRowKind, MenuRowState, MenuSubmenu,
    MenuSubmenuState, MenuSurfaceKind,
};
mod menubar;
pub use menubar::{Menubar, MenubarMenu, MenubarOpenChangeReason};
mod navigation_menu;
pub use navigation_menu::{
    NavigationLink, NavigationMenu, NavigationOpenChangeReason, NavigationPanel,
};
mod context_menu;
pub use context_menu::{ContextMenu, ContextMenuOpenChangeReason};
mod toast;
mod live_region;
pub use toast::{Toast, ToastActionError, ToastActions, ToastOpenChangeReason, ToastTimeout,
    ToastAction, ToastActionBehavior, ToastDismissReason, ToastId, ToastKind, ToastManager,
    ToastManagerError, ToastMessage, ToastMotion, ToastSwipeDirection, ToastAppearance, ToastGlyph, ToastStack, ToastPriority};
pub mod dock;
pub use dock::{Dock, DockAppearance, DockAxis, DockError, DockEvent, DockNode, DockNodeId, DockPanel, DockPanelId, DockPlacement, DockSide, DockSnapshot, DockState, DockTabPresentation};

mod resizable;
pub use resizable::{ResizeMotion, ResizeCollapseEdge, ResizeHandle, ResizeLimits, PanelLimits, Resizable, ResizableAppearance, ResizablePanel, ResizeChange, ResizeReason, resize_panels};
mod color_picker;
pub use color_picker::{ColorFormat, ColorPickerError, ColorPickerValue, ColorPicker, ColorPickerChange, ColorPickerChangeReason, ColorPickerChannel, ColorPickerSwatch, ColorPickerSwatchItem, ColorPickerPresentation, ColorPlaneFacts, ColorPlanePresentation};
mod command;
pub use command::{CommandDialogShortcut, CommandDialogShortcutError, CommandTab, CommandTabs, CommandTabFacts, CommandHeaderFacts, CommandEnvironment};
pub use command::{CommandInputHost,CommandInputAction,Command, CommandAppearance, CommandItem, CommandNavigation,
    CommandSearch, CommandSuggestions, CommandBoundaryPolicy, CommandEscapePolicy, CommandPointerPolicy,
    CommandInputFacts, CommandRowFacts, CommandListRow, CommandListFacts, CommandFooterFacts,
    CommandFrameFacts, CommandPartsPresentation, CommandRevealPolicy, CommandListLayout, CommandListState};
mod otp_field;
pub use otp_field::{OtpField, OtpSlotState};
mod tooltip;
pub use tooltip::{Tooltip, TooltipActions, TooltipActionError, TooltipCursorAxis, TooltipGroup, TooltipOpenChangeReason};
mod dialog;
pub use dialog::{AlertDialog, Dialog, DialogOpenChangeReason};
/// Logical inline direction shared by controls and scroll containers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ltr,
    Rtl,
}
mod popover;
pub use popover::{
    Popover, PopoverArrow, PopoverArrowState, PopoverClose, PopoverDescription, PopoverFocusTarget,
    PopoverOpenChangeReason, PopoverPopup, PopoverPositioner, PopoverTitle, PopoverTrigger,
};
mod select;
pub use select::{
    DecorativeElement,
    Select, SelectAppearance, SelectGlyph, SelectGroup, SelectGroupLabel, SelectIcon, SelectItem, SelectItemIndicator,
    SelectItemState, SelectItemText, SelectIndicatorPresentation, SelectList, SelectListLayers,
    SelectListPresentation, SelectRowPresentation, SelectIconPresentation, SelectPartsPresentation,
    SelectOpenChangeReason, SelectPopup,
    SelectPositioner, SelectScrollDownArrow, SelectScrollUpArrow, SelectSeparator, SelectTrigger,
    SelectTriggerAppearance, SelectTriggerState, SelectValue, SelectValueChangeReason,
};
mod collection;
mod popup;
pub use popup::{
    PopupActions, PopupAlign, PopupAxisCollision, PopupBackdrop, PopupCompletionError,
    PopupDismissReason, PopupEdge, PopupExit, PopupExitToken, PopupFade, PopupModality, PopupMotion, PopupMotionAxes, PopupPhase,
    PopupPresence, PopupSide, PopupSurfaceState, PopupTransformOrigin, PopupViewportAnchor, PopupVisibility,
};
mod scroll_area;
pub use scroll_area::{
    ScrollArea, ScrollAreaAxes, ScrollAreaContent, ScrollAreaCorner, ScrollAreaDirection,
    ScrollAreaEdges, ScrollAreaScrollbar, ScrollAreaScrollbarState, ScrollAreaState,
    ScrollAreaThumb, ScrollAreaViewport, ScrollFade, ScrollViewportPresentation,
};
mod avatar;
pub use avatar::{Avatar, AvatarFallback, AvatarImage, AvatarLoadingStatus, AvatarState};
mod accordion;
mod checkbox_group;
pub use checkbox_group::{CheckboxGroup, CheckboxGroupItem, CheckboxGroupParent, CheckboxKeyboardPolicy, CheckboxGroupItemPresentation, CheckboxGroupItemParts, CheckboxGroupRowPresentation, CheckboxGroupListPresentation, CheckboxGroupPresentation};
mod collapsible;
mod form;
pub use form::{
    Form, FormActions, FormEntry, FormError, FormErrors, FormFieldValue, FormSubmission,
    FormSubmitReason, FormValue, FormValues,
};
mod fieldset;
pub use fieldset::{Fieldset, FieldsetLegend};
mod field;
pub use field::{
    Field, FieldActions, FieldControl, FieldControlBinding, FieldControlItem, FieldDescription,
    FieldError, FieldErrorKind, FieldErrorMatch, FieldLabel, FieldLabelBehavior, FieldParts,
    FieldPresentationState, FieldState,
    FieldValidationError, FieldValidationMode, FieldValidity,
};
mod number_field;
pub use number_field::{
    NumberField, NumberFieldChange, NumberFieldChangeReason, NumberFieldFormat, NumberFieldGroup,
    NumberFieldInput, NumberFieldParse, NumberFieldScrubArea, NumberFieldStepper,
    NumberFieldInputInteraction, NumberFieldInputMode, NumberFieldScrubFacts, NumberFieldRangeBehavior,
};
mod input;
pub use input::{
    InputTextAlignment,
    Input, InputSelection, InputMode, InputResize, TextInputState, TextInputAppearance, InputGroup,
    InputGroupAddonKind, InputGroupAddonAlign, InputGroupState, InputGroupControlAppearance,
    InputGroupAppearance,
};
#[cfg(feature = "calendar")]
mod calendar;
#[cfg(feature = "calendar")]
pub use chrono::Datelike;
#[cfg(feature = "calendar")]
pub use calendar::{Calendar, CalendarAppearance, CalendarChangeReason, CalendarDate, CalendarDayState, CalendarNavigation, CalendarRange, CalendarValue, CalendarWeekday, CalendarCaptionLayout, CalendarHeaderLayout, CalendarDayDetail, CalendarDayContentFacts, CalendarOrientation, CalendarPresentation, CalendarVisualFacts, CalendarDayVisual, CalendarNavigationVisual, CalendarMonthMotion, CalendarMonthCompletion, CalendarCaptionFrame, CalendarGridFrame, CalendarMonthSize, CalendarHeaderPresentation, CalendarStripFrame, CalendarStripVisual, CalendarHeaderFacts};
#[cfg(feature = "calendar")]
mod date_picker;
#[cfg(feature = "calendar")]
pub use date_picker::{
    DatePicker, DatePickerPreset, DatePickerOpenChangeReason, DatePickerSelectionBehavior,
    DatePickerTimeValue, DatePickerTimePart, DatePickerLayout,
    DatePickerAutoMetrics, DatePickerLayoutFacts, DatePickerLayoutChrome,
    TimeOfDay, InvalidTime, HourCycle, TimeRange, TimeSlot, time_slots, nearest_time_slot,
    format_time_duration, TimeField, TimeFieldOptions,
};
mod meter;
mod separator;
pub use separator::{Separator, SeparatorKind};
mod progress;
pub use meter::{Meter, MeterValue};
pub use progress::{Progress, ProgressState, ProgressStatus};
mod slider;
pub use slider::{
    SliderPresentationFacts, SliderThumbPresentationFacts, Slider, SliderChange, SliderChangeReason, SliderCollision, SliderDirection, SliderScale,
    SliderThumb, SliderThumbAlignment, SliderTrack, SliderValue,
};
mod tabs;
mod toggle;
mod toggle_group;
mod toolbar;
pub use accordion::{Accordion, AccordionItem, AccordionSelection};
pub use collapsible::{
    Collapsible, CollapsiblePanel, PanelPhase, PanelRetention, PanelState, PanelTransition,
};
use gpui::Refineable;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementContextScope, ElementId, FocusHandle,
    InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, Role, SharedString,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Toggled, Window, div,
    prelude::FluentBuilder,
};
pub use tabs::{TabActivation, TabItem, Tabs};
pub use toggle::Toggle;
pub use toggle_group::{ToggleGroup, ToggleGroupItem};
pub use toolbar::{Toolbar, ToolbarItem};

use std::{collections::HashMap, rc::Rc};

/// Inherited icon size in logical pixels, independent of any theme palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconSize(pub f32);

/// The application-wide light or dark override, independent of a style palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorScheme {
    Light,
    Dark,
}
impl gpui::Global for ColorScheme {}
impl ColorScheme {
    /// Reads the application override, or this window's appearance in system mode.
    pub fn current(window: &Window, cx: &App) -> Self {
        cx.try_global::<Self>()
            .copied()
            .unwrap_or_else(|| window.appearance().into())
    }

    /// Sets the application override; None returns all windows to system mode.
    pub fn set_override(scheme: Option<Self>, cx: &mut App) {
        match scheme {
            Some(scheme) => cx.set_global(scheme),
            None => {
                if cx.has_global::<Self>() {
                    cx.remove_global::<Self>();
                }
            }
        }
        cx.refresh_windows();
    }
}
impl From<gpui::WindowAppearance> for ColorScheme {
    fn from(appearance: gpui::WindowAppearance) -> Self {
        match appearance {
            gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight => Self::Light,
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark => Self::Dark,
        }
    }
}

/// The selection policy is explicit in the value, so single mode cannot contain
/// multiple selected items. An empty selection is permitted in either mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection<T> {
    Single(Option<T>),
    Multiple(Vec<T>),
}
impl<T: Clone + PartialEq> Selection<T> {
    pub fn contains(&self, value: &T) -> bool {
        match self {
            Self::Single(selected) => selected.as_ref() == Some(value),
            Self::Multiple(values) => values.contains(value),
        }
    }
    /// Tests whether a disclosure item is open.
    pub fn is_open(&self, value: &T) -> bool {
        self.contains(value)
    }
    /// Returns a proposed value; the application decides whether to accept it.
    pub fn toggled(&self, value: &T) -> Self {
        match self {
            Self::Single(selected) => Self::Single(if selected.as_ref() == Some(value) {
                None
            } else {
                Some(value.clone())
            }),
            Self::Multiple(values) => Self::Multiple(toggled_values(values, value)),
        }
    }
}

/// Toggles a value in an ordered, application-owned multiple selection.
fn toggled_values<T: Clone + PartialEq>(selected: &[T], value: &T) -> Vec<T> {
    if selected.contains(value) {
        selected
            .iter()
            .filter(|item| *item != value)
            .cloned()
            .collect()
    } else {
        selected
            .iter()
            .cloned()
            .chain(std::iter::once(value.clone()))
            .collect()
    }
}

type Activation = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

fn field_activation(
    activation: Option<Activation>,
    field: Option<&FieldControlBinding>,
) -> Option<Activation> {
    activation.map(|activate| match field {
        Some(field) => field.wrap_activation(activate),
        None => activate,
    })
}

/// How a component permits focus while activation is disabled.
#[derive(Clone, Copy)]
enum DisabledFocus {
    RetainCurrent,
    Focusable,
}

/// Shared press/focus mechanics, without a public component's role or state policy.
/// Callers set semantics and explicitly choose disabled-focus behavior at render.
struct Pressable {
    id: ElementId,
    element: Stateful<Div>,
    disabled: bool,
    activation: Option<Activation>,
    focus: Option<FocusHandle>,
    tab_stop: bool,
    hover_style: Option<StyleRefinement>,
    active_style: Option<StyleRefinement>,
    disabled_style: Option<StyleRefinement>,
    field: Option<FieldControlBinding>,
}
impl Pressable {
    fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            disabled: false,
            activation: None,
            focus: None,
            tab_stop: true,
            hover_style: None,
            active_style: None,
            disabled_style: None,
            field: None,
        }
    }
    fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    fn resolve_focus(&self, window: &mut Window, cx: &mut App) -> FocusHandle {
        self.focus.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        })
    }
    fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
    fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.element = self.element.focus_visible(style);
        self
    }
    fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.hover_style = Some(style(StyleRefinement::default()));
        self
    }
    fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.active_style = Some(style(StyleRefinement::default()));
        self
    }
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    fn on_click(
        mut self,
        activation: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.activation = Some(Rc::new(activation));
        self
    }
    fn with_field(mut self, binding: FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.field = Some(match self.field.take() {
            Some(parent) => binding.compose_with(parent),
            None => binding,
        });
        self
    }
    fn render(
        mut self,
        disabled_focus: DisabledFocus,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let inherited = fieldset::controls_disabled(window);
        self.disabled |= inherited;
        let disabled_focus = if inherited {
            DisabledFocus::RetainCurrent
        } else {
            disabled_focus
        };
        let focus = self.resolve_focus(window, cx);
        let focus = focus.tab_index(0).tab_stop(self.tab_stop);
        let mut element = self.element;
        if let Some(field) = &self.field {
            element = field.decorate(element);
            if !self.disabled {
                field.register_focus(&focus);
            }
        }
        element = element.aria_disabled(self.disabled);
        if self.disabled {
            if let Some(style) = self.disabled_style {
                element.style().refine(&style);
            }
            match disabled_focus {
                DisabledFocus::Focusable => {
                    element = element.track_focus(&focus.tab_index(0).tab_stop(self.tab_stop))
                }
                DisabledFocus::RetainCurrent if focus.is_focused(window) => {
                    element = element.track_focus(&focus.tab_index(0).tab_stop(false));
                }
                DisabledFocus::RetainCurrent => {}
            }
            return element.on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            });
        }
        element = element
            .when_some(self.hover_style, |element, style| element.hover(|_| style))
            .when_some(self.active_style, |element, style| {
                element.active(|_| style)
            })
            .track_focus(&focus);
        let activation = field_activation(self.activation, self.field.as_ref());
        if let (Some(field), Some(activate)) = (&self.field, &activation) {
            field.register_activation(&focus, activate.clone());
        }
        element.when_some(activation, |element, activate| {
            element.on_click(move |event, window, cx| {
                cx.stop_propagation();
                activate(event, window, cx);
            })
        })
    }
}
impl Styled for Pressable {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for Pressable {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements);
    }
}

/// A button whose appearance is supplied by its caller.
///
/// Pointer, Enter, Space and accessibility activation use shared press mechanics.
/// Button owns its button role and disabled-focus policy. Disabled buttons suppress
/// activation; focusable_when_disabled optionally keeps them in focus traversal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonType {
    Button,
    Submit,
}

#[derive(IntoElement)]
pub struct Button {
    layout_capture: Option<Rc<std::cell::Cell<Option<gpui::LayoutId>>>>,
    control: Pressable,
    disabled_focus: DisabledFocus,
    button_type: ButtonType,
    pressed: Option<bool>,
}
impl Button {
    pub(crate) fn capture_layout(mut self, capture: Rc<std::cell::Cell<Option<gpui::LayoutId>>>) -> Self {
        self.layout_capture = Some(capture);
        self
    }
    /// Disables this button's pointer target independently of keyboard focus and accessibility.
    pub fn pointer_interactive(mut self, interactive: bool) -> Self {
        self.control.element = self.control.element.pointer_interactive(interactive);
        self
    }

    /// Reports the button border box after prepaint in its visual transform.
    pub fn on_prepainted(
        mut self,
        listener: impl Fn(gpui::Bounds<gpui::Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.control.element = self.control.element.on_prepainted(listener);
        self
    }

    /// Observes native press presentation and the effective disabled state.
    pub fn on_press_change(
        mut self,
        listener: impl Fn(&gpui::PressState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.control.element = self.control.element.on_press_change(listener);
        self
    }

    /// Composites overlapping children before applying the button's opacity.
    pub fn composite_opacity(mut self) -> Self {
        self.control.element = self.control.element.composite_opacity();
        self
    }
    /// Applies a visual transition without changing button activation semantics.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.control.element = self.control.element.transition(transition);
        self
    }
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            control: Pressable::new(id),
            layout_capture: None,
            disabled_focus: DisabledFocus::RetainCurrent,
            button_type: ButtonType::Button,
            pressed: None,
        }
    }
    /// Exposes persistent application-owned AX pressed state, without changing input or activation.
    /// This is independent of transient pointer/key pressure observed by `on_press_change`.
    /// None omits the AX attribute; Some(false) and Some(true) explicitly expose toggle state.
    pub fn pressed(mut self, pressed: Option<bool>) -> Self {
        self.pressed = pressed;
        self
    }

    /// Chooses ordinary activation or submission of the containing Form.
    pub fn button_type(mut self, button_type: ButtonType) -> Self {
        self.button_type = button_type;
        self
    }
    /// Shares the control's focus identity with a composite control or its caller.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.control = self.control.track_focus(focus);
        self
    }
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.control = self.control.tab_stop(tab_stop);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(label);
        self
    }
    /// Supplies hover presentation while the control is enabled.
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.hover(style);
        self
    }
    /// Supplies pointer-press presentation while the control is enabled.
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.active(style);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus_visible(style);
        self
    }
    /// Supplies presentation for the effective disabled state, including Fieldset inheritance.
    pub fn disabled_style(
        mut self,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.control.disabled_style = Some(style(StyleRefinement::default()));
        self
    }
    pub fn has_popup(mut self, popup: Option<gpui::accesskit::HasPopup>) -> Self {
        self.control.element = self.control.element.aria_has_popup(popup);
        self
    }
    /// Reports an in-progress operation without changing activation or focus semantics.
    pub fn busy(mut self, busy: bool) -> Self {
        self.control.element = self.control.element.aria_busy(busy);
        self
    }

    /// Exposes validity to assistive technology without adding visual styles.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.control.element = self.control.element.aria_invalid(invalid);
        self
    }
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.control.element = self.control.element.aria_expanded(expanded);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }
    /// Allows focus without activation when this button is disabled. Other
    /// components determine their own disabled-focus policy independently.
    pub fn focusable_when_disabled(mut self, focusable: bool) -> Self {
        self.disabled_focus = if focusable {
            DisabledFocus::Focusable
        } else {
            DisabledFocus::RetainCurrent
        };
        self
    }
    pub fn on_click(
        mut self,
        activation: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.control = self.control.on_click(activation);
        self
    }
}
impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}
impl Button {
    pub(crate) fn render_with_role(
        mut self,
        role: Role,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        if self.button_type == ButtonType::Submit {
            if let Some(submit) = form::submit_action(window, FormSubmitReason::Button) {
                let activate = self.control.activation.take();
                self.control.activation = Some(Rc::new(move |event, window, cx| {
                    if let Some(activate) = &activate {
                        activate(event, window, cx);
                    }
                    if !window.default_prevented() {
                        submit(window, cx);
                    }
                }));
            }
        }
        self.control.element = self.control.element.role(role).when_some(self.pressed, |element, pressed| element.aria_toggled(Toggled::from(pressed)));
        self.control.render(self.disabled_focus, window, cx)
    }
}
/// Records the native button root without adding a layout box or changing its role.
struct ButtonLayoutCapture {
    child: AnyElement,
    layout: Rc<std::cell::Cell<Option<gpui::LayoutId>>>,
}
impl IntoElement for ButtonLayoutCapture {
    type Element = Self;
    fn into_element(self) -> Self { self }
}
impl gpui::Element for ButtonLayoutCapture {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (gpui::LayoutId, ()) {
        let id = self.child.request_layout(window, cx);
        self.layout.set(Some(id));
        (id, ())
    }
    fn prepaint(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, _: gpui::Bounds<gpui::Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.prepaint(window, cx);
    }
    fn paint(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, _: gpui::Bounds<gpui::Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.paint(window, cx);
    }
}
impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let capture = self.layout_capture.clone();
        let child = self.render_with_role(Role::Button, window, cx).into_any_element();
        match capture {
            Some(layout) => ButtonLayoutCapture { child, layout }.into_any_element(),
            None => child,
        }
    }
}

/// A native link inheriting disabled state from its containing Fieldset.
/// URL semantics and pointer, Enter and accessibility activation remain owned by GPUI.
#[derive(IntoElement)]
pub struct Link {
    native: gpui::Link,
    disabled: bool,
}
impl Link {
    /// Creates a link with the native URL and activation policy.
    pub fn new(id: impl Into<ElementId>, url: impl Into<SharedString>) -> Self {
        Self {
            native: gpui::Link::new(id, url),
            disabled: false,
        }
    }
    /// Disables activation in addition to inherited Fieldset restrictions.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Sets the accessible name independently of visual content.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.native = self.native.aria_label(label);
        self
    }
}
impl Styled for Link {
    fn style(&mut self) -> &mut StyleRefinement {
        self.native.style()
    }
}
impl ParentElement for Link {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.native.extend(children);
    }
}
impl InteractiveElement for Link {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.native.interactivity()
    }
}
impl StatefulInteractiveElement for Link {}
impl RenderOnce for Link {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        self.native
            .disabled(self.disabled || fieldset::controls_disabled(window))
    }
}

/// Application-owned checkbox value. Mixed represents a partially selected group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Checked,
    Mixed,
}

impl CheckState {
    /// Activating a mixed checkbox selects it; activating a selected one clears it.
    pub fn toggled(self) -> Self {
        match self {
            Self::Unchecked | Self::Mixed => Self::Checked,
            Self::Checked => Self::Unchecked,
        }
    }

    fn accessibility_value(self) -> Toggled {
        match self {
            Self::Unchecked => Toggled::False,
            Self::Checked => Toggled::True,
            Self::Mixed => Toggled::Mixed,
        }
    }
}

/// A controlled checkbox without presentation styles.
///
/// The application supplies its value on each render and persists changes from
/// `on_change`. Pointer and Space activation toggle the value; Enter does not.
#[derive(IntoElement)]
pub struct Checkbox {
    control: Pressable,
    state: CheckState,
}

impl Checkbox {
    /// Reads disabled state inherited from an enclosing Fieldset.
    pub fn effective_disabled(&self, window: &Window) -> bool {
        self.control.disabled || fieldset::controls_disabled(window)
    }
    /// Shares the checkbox focus identity with caller-owned presentation.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.control = self.control.track_focus(focus);
        self
    }
    /// Exposes validity to assistive technology without adding visual styles.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.control.element = self.control.element.aria_invalid(invalid);
        self
    }
    /// Expands pointer targeting without changing control geometry.
    pub fn hit_slop(mut self, insets: gpui::Edges<gpui::Pixels>) -> Self {
        self.control.element = self.control.element.hit_slop(insets);
        self
    }
    /// Applies a rendering transition independently of activation and selection.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.control.element = self.control.element.transition(transition);
        self
    }

    /// Composites overlapping presentation elements before applying opacity.
    pub fn composite_opacity(mut self) -> Self {
        self.control.element = self.control.element.composite_opacity();
        self
    }
    pub fn new(id: impl Into<ElementId>, state: CheckState) -> Self {
        let control = Pressable::new(id);
        Self { control, state }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(label);
        self
    }

    /// Supplies hover presentation while the control is enabled.
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.hover(style);
        self
    }
    /// Supplies pointer-press presentation while the control is enabled.
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.active(style);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus_visible(style);
        self
    }

    pub fn on_change(
        mut self,
        change: impl Fn(&CheckState, &mut Window, &mut App) + 'static,
    ) -> Self {
        let state = self.state;
        self.control = self
            .control
            .on_click(move |_, window, cx| change(&state.toggled(), window, cx));
        self
    }
}

impl Styled for Checkbox {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}

impl ParentElement for Checkbox {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        checkbox_semantics(self.control, self.state).render(
            DisabledFocus::RetainCurrent,
            window,
            cx,
        )
    }
}
/// Applies checkbox semantics independently of any public component's rendering.
pub(crate) fn checkbox_role(mut control: Pressable, state: CheckState) -> Pressable {
    control.element = control.element.role(Role::CheckBox).aria_toggled(state.accessibility_value());
    control
}

fn checkbox_semantics(control: Pressable, state: CheckState) -> Pressable {
    let mut control = checkbox_role(control, state);
    control.element = control.element.capture_key_down(suppress_enter_activation);
    control
}

/// An application-controlled on/off switch without presentation styles.
///
/// Pointer, Enter, Space, and accessibility activation report the next boolean
/// value. The caller persists it and supplies it again on the next render.
/// Read-only switches retain focus and suppress changes; disabled switches
/// also leave Tab traversal. Track and thumb presentation belong to the caller.
#[derive(IntoElement)]
pub struct Switch {
    control: Pressable,
    checked: bool,
    read_only: bool,
    change: Option<SelectionHandler<bool>>,
    drag: Option<SwitchDrag>,
    drag_observer: Option<switch_drag::Observer>,
    press_observer: Option<Rc<dyn Fn(&gpui::PressState, &mut Window, &mut App)>>,
}

impl Switch {
    /// Composites overlapping presentation elements before applying opacity.
    pub fn composite_opacity(mut self) -> Self {
        self.control.element = self.control.element.composite_opacity();
        self
    }
    /// Applies a rendering transition without changing activation or selection rules.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.control.element = self.control.element.transition(transition);
        self
    }
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        let control = Pressable::new(id);
        Self {
            control,
            checked,
            read_only: false,
            change: None,
            drag: None,
            drag_observer: None,
            press_observer: None,
        }
    }

    /// Enables native horizontal pointer dragging with caller-supplied presentation geometry.
    pub fn drag(mut self, drag: SwitchDrag) -> Self {
        self.drag = Some(drag);
        self
    }
    /// Observes pointer gesture facts; value changes remain on `on_change`.
    pub fn on_drag_change(
        mut self,
        observer: impl Fn(&SwitchDragEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.drag_observer = Some(Rc::new(observer));
        self
    }
    /// Reads the current Field/Fieldset-disabled fact before composing presentation.
    pub fn effective_disabled(&self, window: &Window) -> bool {
        self.control.disabled || fieldset::controls_disabled(window)
    }
    /// Observes native press facts without changing activation timing.
    pub fn on_press_change(
        mut self,
        observer: impl Fn(&gpui::PressState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press_observer = Some(Rc::new(observer));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.control = self.control.track_focus(focus);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(label);
        self
    }

    /// Supplies hover presentation while the control is enabled.
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.hover(style);
        self
    }
    /// Supplies pointer-press presentation while the control is enabled.
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.active(style);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus_visible(style);
        self
    }

    pub fn on_change(mut self, change: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}

impl Styled for Switch {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}

impl ParentElement for Switch {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}

impl RenderOnce for Switch {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.control.disabled = self.effective_disabled(window);
        let change = self.change.filter(|_| !self.read_only);
        let focus = self.control.resolve_focus(window, cx);
        self.control = self.control.track_focus(&focus);
        if self.drag.is_some() || self.press_observer.is_some() {
            let observer = self.press_observer;
            self.control.element =
                self.control
                    .element
                    .on_press_change(move |state, window, cx| {
                        if let Some(observer) = &observer {
                            observer(state, window, cx);
                        }
                    });
        }
        let drag = self.drag.map(|config| {
            switch_drag::Controller::prepare(
                self.control.id.clone(),
                config,
                self.checked,
                self.control.disabled,
                self.read_only,
                focus,
                change.clone(),
                self.control.field.clone(),
                self.drag_observer,
                window,
                cx,
            )
        });
        self.control.element = self
            .control
            .element
            .role(Role::Switch)
            .aria_read_only(self.read_only)
            .aria_toggled(Toggled::from(self.checked));
        let activation = boolean_activation(self.checked, change);
        self.control.activation = Some(match &drag {
            Some(drag) => drag.wrap_activation(activation),
            None => activation,
        });
        if let Some(drag) = &drag {
            self.control.element = self.control.element.child(drag.overlay());
        }
        self.control
            .render(DisabledFocus::RetainCurrent, window, cx)
    }
}
/// Requests the inverse of an application-owned boolean value on activation.
fn boolean_activation(value: bool, change: Option<SelectionHandler<bool>>) -> Activation {
    Rc::new(move |_, window, cx| {
        if let Some(change) = &change {
            change(&!value, window, cx);
        }
    })
}

fn suppress_enter_activation(event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.key == "enter" {
        window.prevent_default();
        cx.stop_propagation();
    }
}

/// An application's value and presentation for one radio option.
/// Radio items must be registered with [`RadioGroup`], directly or through Field.
/// The group prepares selection and focus before rendering; rendering an
/// unregistered item is an error.
pub struct RadioItem<T> {
    value: T,
    control: Pressable,
    prepared: Option<RadioItemState<T>>,
}

impl<T> RadioItem<T> {
    /// Shares the item's focus identity with caller-owned presentation.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.control = self.control.track_focus(focus);
        self
    }

    /// Reports the item's actual border box using [`gpui::Div::on_prepainted`] coordinates.
    pub fn on_prepainted(
        mut self,
        listener: impl Fn(gpui::Bounds<gpui::Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.control.element = self.control.element.on_prepainted(listener);
        self
    }

    /// Expands pointer targeting without changing the option's layout.
    pub fn hit_slop(mut self, insets: gpui::Edges<gpui::Pixels>) -> Self {
        self.control.element = self.control.element.hit_slop(insets);
        self
    }
    /// Applies a visual transition independently of group selection.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.control.element = self.control.element.transition(transition);
        self
    }
    /// Composites overlapping children before applying disabled opacity.
    pub fn composite_opacity(mut self) -> Self {
        self.control.element = self.control.element.composite_opacity();
        self
    }
    pub fn new(id: impl Into<ElementId>, value: T) -> Self {
        let control = Pressable::new(id);
        Self {
            value,
            control,
            prepared: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(label);
        self
    }

    /// Supplies hover presentation while the control is enabled.
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.hover(style);
        self
    }
    /// Supplies pointer-press presentation while the control is enabled.
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.active(style);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus_visible(style);
        self
    }
}

impl<T> Styled for RadioItem<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}

impl<T> ParentElement for RadioItem<T> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}

struct RadioItemState<T> {
    entries: Rc<[ChoiceFocus<T>]>,
    index: usize,
    tab_entry: Option<usize>,
    selected: Option<T>,
    read_only: bool,
    keyboard_policy: RadioKeyboardPolicy,
    change: Option<SelectionHandler<T>>,
}
impl<T: Clone + Eq + 'static> IntoElement for RadioItem<T> {
    type Element = gpui::ViewElement<Self>;
    fn into_element(self) -> Self::Element {
        gpui::ViewElement::new(self)
    }
}
impl<T: Clone + Eq + 'static> FieldControl for RadioItem<T> {
    type Value = bool;
    fn field_value(&self) -> bool {
        self.prepared
            .as_ref()
            .expect("RadioItem must be registered with RadioGroup before rendering")
            .selected
            .as_ref()
            == Some(&self.value)
    }
    fn field_filled(&self) -> bool {
        self.field_value()
    }
    fn field_disabled(&self) -> bool {
        self.control.disabled
    }
    fn field_label_behavior(&self) -> FieldLabelBehavior {
        FieldLabelBehavior::Activate
    }
    fn with_field(mut self, binding: FieldControlBinding) -> Self {
        self.control = self.control.with_field(binding);
        self
    }
}
gpui::actions!(
    radio_keyboard,
    [RadioPrevious, RadioNext, RadioFirst, RadioLast, RadioSelect]
);

struct RadioKeyboardBindings;
impl gpui::Global for RadioKeyboardBindings {}

fn ensure_radio_keyboard_bindings(cx: &mut App) {
    if cx.has_global::<RadioKeyboardBindings>() {
        return;
    }
    cx.bind_keys([
        gpui::KeyBinding::new("left", RadioPrevious, Some("KinuRadio")),
        gpui::KeyBinding::new("up", RadioPrevious, Some("KinuRadio")),
        gpui::KeyBinding::new("right", RadioNext, Some("KinuRadio")),
        gpui::KeyBinding::new("down", RadioNext, Some("KinuRadio")),
        gpui::KeyBinding::new("left", RadioPrevious, Some("KinuRadioExtended")),
        gpui::KeyBinding::new("up", RadioPrevious, Some("KinuRadioExtended")),
        gpui::KeyBinding::new("right", RadioNext, Some("KinuRadioExtended")),
        gpui::KeyBinding::new("down", RadioNext, Some("KinuRadioExtended")),
        gpui::KeyBinding::new("home", RadioFirst, Some("KinuRadioExtended")),
        gpui::KeyBinding::new("end", RadioLast, Some("KinuRadioExtended")),
        gpui::KeyBinding::new("enter", RadioSelect, Some("KinuRadioExtended")),
    ]);
    cx.set_global(RadioKeyboardBindings);
}

fn navigate_radio<T: Clone + Eq + 'static>(
    state: &RadioItemState<T>,
    direction: Navigation,
    field: Option<&FieldControlBinding>,
    window: &mut Window,
    cx: &mut App,
) {
    window.prevent_default();
    if let Some(next) = choice_neighbor(&state.entries, state.index, direction) {
        let item = &state.entries[next];
        item.focus.focus(window, cx);
        select_radio(state, next, field, window, cx);
    }
}

fn select_radio<T: Clone + Eq + 'static>(
    state: &RadioItemState<T>,
    index: usize,
    field: Option<&FieldControlBinding>,
    window: &mut Window,
    cx: &mut App,
) {
    let item = &state.entries[index];
    if !state.read_only && !item.disabled && state.selected.as_ref() != Some(&item.value) {
        if let Some(change) = &state.change {
            if let Some(field) = field {
                field.interacted(window, cx);
            }
            change(&item.value, window, cx);
        }
    }
}

impl<T: Clone + Eq + 'static> RenderOnce for RadioItem<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self
            .prepared
            .take()
            .expect("RadioItem must be registered with RadioGroup before rendering");
        let checked = state.selected.as_ref() == Some(&self.value);
        let change = state.change.clone();
        let value = self.value;
        let read_only = state.read_only;
        self.control = self
            .control
            .track_focus(&state.entries[state.index].focus)
            .tab_stop(state.tab_entry == Some(state.index))
            .on_click(move |_, window, cx| {
                if !checked && !read_only {
                    if let Some(change) = &change {
                        change(&value, window, cx);
                    }
                }
            });
        ensure_radio_keyboard_bindings(cx);
        let disabled = self.control.disabled;
        let field = self.control.field.clone();
        let total = state.entries.len();
        let owns_navigation = !disabled && state.entries[state.index].focus.is_focused(window);
        self.control.element = self
            .control
            .element
            .role(Role::RadioButton)
            .aria_toggled(Toggled::from(checked))
            .aria_selected(checked)
            .aria_position_in_set(state.index + 1)
            .aria_size_of_set(total)
            .capture_key_down(suppress_enter_activation);
        if owns_navigation {
            let previous = Rc::new(state);
            let next = previous.clone();
            let first = previous.clone();
            let last = previous.clone();
            let select = previous.clone();
            let previous_field = field.clone();
            let next_field = field.clone();
            let first_field = field.clone();
            let last_field = field.clone();
            let context = match previous.keyboard_policy {
                RadioKeyboardPolicy::Native => "KinuRadio",
                RadioKeyboardPolicy::Extended => "KinuRadioExtended",
            };
            let extended = previous.keyboard_policy == RadioKeyboardPolicy::Extended;
            self.control.element = self
                .control
                .element
                .key_context(context)
                .on_action(move |_: &RadioPrevious, window, cx| {
                    navigate_radio(
                        &previous,
                        Navigation::Previous,
                        previous_field.as_ref(),
                        window,
                        cx,
                    );
                })
                .on_action(move |_: &RadioNext, window, cx| {
                    navigate_radio(&next, Navigation::Next, next_field.as_ref(), window, cx);
                })
                .when(extended, |element| {
                    element
                        .on_action(move |_: &RadioFirst, window, cx| {
                            navigate_radio(
                                &first,
                                Navigation::First,
                                first_field.as_ref(),
                                window,
                                cx,
                            );
                        })
                        .on_action(move |_: &RadioLast, window, cx| {
                            navigate_radio(
                                &last,
                                Navigation::Last,
                                last_field.as_ref(),
                                window,
                                cx,
                            );
                        })
                        .on_action(move |_: &RadioSelect, window, cx| {
                            window.prevent_default();
                            select_radio(&select, select.index, field.as_ref(), window, cx);
                        })
                });
        }
        self.control
            .render(DisabledFocus::RetainCurrent, window, cx)
    }
}

type SelectionHandler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

struct ChoiceFocus<T> {
    value: T,
    focus: FocusHandle,
    disabled: bool,
}

use collection::{CollectionItem, CollectionNavigation as Navigation, navigation_target};

/// Finds an enabled neighbor in render order, wrapping at the group's ends.
fn choice_neighbor<T>(
    items: &[ChoiceFocus<T>],
    from: usize,
    direction: Navigation,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let entries = items
        .iter()
        .map(|item| CollectionItem {
            text: "",
            enabled: !item.disabled,
        })
        .collect::<Vec<_>>();
    navigation_target(&entries, Some(from), direction)
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct ChoiceNavigate {
    direction: Navigation,
}
struct ChoiceKeyboardBindings;
impl gpui::Global for ChoiceKeyboardBindings {}
fn ensure_choice_keyboard_bindings(cx: &mut App) {
    if cx.has_global::<ChoiceKeyboardBindings>() {
        return;
    }
    for (context, previous, next) in [
        ("KinuChoiceHorizontal", "left", "right"),
        ("KinuChoiceVertical", "up", "down"),
    ] {
        cx.bind_keys([
            gpui::KeyBinding::new(
                previous,
                ChoiceNavigate {
                    direction: Navigation::Previous,
                },
                Some(context),
            ),
            gpui::KeyBinding::new(
                next,
                ChoiceNavigate {
                    direction: Navigation::Next,
                },
                Some(context),
            ),
            gpui::KeyBinding::new(
                "home",
                ChoiceNavigate {
                    direction: Navigation::First,
                },
                Some(context),
            ),
            gpui::KeyBinding::new(
                "end",
                ChoiceNavigate {
                    direction: Navigation::Last,
                },
                Some(context),
            ),
        ]);
    }
    cx.set_global(ChoiceKeyboardBindings);
}
/// Gives only the focused, enabled composite control ownership of its navigation actions.
fn choice_navigation_control(
    mut control: Pressable,
    orientation: gpui::Orientation,
    window: &mut Window,
    cx: &mut App,
    navigate: impl Fn(Navigation, &mut Window, &mut App) + 'static,
) -> Pressable {
    ensure_choice_keyboard_bindings(cx);
    let focus = control
        .focus
        .as_ref()
        .expect("composite navigation requires a prepared focus handle")
        .clone();
    if control.disabled || fieldset::controls_disabled(window) || !focus.is_focused(window) {
        return control;
    }
    let context = match orientation {
        gpui::Orientation::Horizontal => "KinuChoiceHorizontal",
        gpui::Orientation::Vertical => "KinuChoiceVertical",
    };
    control.element = control.element.key_context(context).on_action(
        move |action: &ChoiceNavigate, window, cx| {
            if !focus.is_focused(window) {
                cx.propagate();
                return;
            }
            window.prevent_default();
            navigate(action.direction, window, cx);
        },
    );
    control
}

/// Gives a button one place in a composite's Tab and arrow-key traversal.
fn roving_control<T: 'static>(
    control: Pressable,
    entries: Rc<[ChoiceFocus<T>]>,
    index: usize,
    tab_entry: Option<usize>,
    orientation: gpui::Orientation,
    window: &mut Window,
    cx: &mut App,
) -> Pressable {
    let disabled = entries[index].disabled;
    let control = control
        .disabled(disabled)
        .track_focus(&entries[index].focus)
        .tab_stop(tab_entry == Some(index));
    choice_navigation_control(
        control,
        orientation,
        window,
        cx,
        move |direction, window, cx| {
            if let Some(next) = choice_neighbor(&entries, index, direction) {
                entries[next].focus.focus(window, cx);
                window.refresh();
            }
        },
    )
}

/// Shares stable focus identities across composite controls and item reordering.
fn choice_entries<T: Clone + 'static>(
    id: ElementId,
    items: impl Iterator<Item = (ElementId, T, bool)>,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::EntityId, Rc<[ChoiceFocus<T>]>) {
    let items = items.collect::<Vec<_>>();
    let handles = window.use_keyed_state((id, "choice-focus"), cx, |_, _| {
        HashMap::<ElementId, FocusHandle>::new()
    });
    let entries = handles.update(cx, |handles, cx| {
        handles.retain(|id, _| items.iter().any(|(item_id, _, _)| item_id == id));
        items
            .into_iter()
            .map(|(id, value, disabled)| ChoiceFocus {
                value,
                focus: handles
                    .entry(id)
                    .or_insert_with(|| cx.focus_handle())
                    .clone(),
                disabled,
            })
            .collect::<Vec<_>>()
            .into()
    });
    (handles.entity_id(), entries)
}

fn with_choice_focus<T: Clone>(entries: &[ChoiceFocus<T>], provided: impl Iterator<Item = Option<FocusHandle>>) -> Rc<[ChoiceFocus<T>]> {
    entries.iter().zip(provided).map(|(entry, focus)| ChoiceFocus {
        value: entry.value.clone(),
        focus: focus.unwrap_or_else(|| entry.focus.clone()),
        disabled: entry.disabled,
    }).collect::<Vec<_>>().into()
}

/// Keyboard activation and boundary-navigation rules for a radio group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadioKeyboardPolicy {
    /// Arrows and Space select; Home, End, and Enter do not select.
    #[default]
    Native,
    /// Home and End select the first/last enabled item; Enter selects the focused item.
    Extended,
}

/// A presentation-independent, controlled single-selection group.
///
/// Applications persist selection through `on_change` and supply it again on each
/// render. Tab enters at the selected enabled item, or the first enabled item if
/// none is selected. Arrows wrap and skip disabled items. Space selects; the
/// default keyboard policy does not select with Enter, Home, or End. An explicit
/// [`RadioKeyboardPolicy::Extended`] enables those additional operations.
/// Re-activating the selected item never clears it or emits a change.
/// Item ids and values must be unique within the group. Ids preserve focus when
/// items are reordered. Read-only groups permit focus movement without selection.
#[derive(IntoElement)]
pub struct RadioGroup<T: Clone + Eq + 'static> {
    id: ElementId,
    element: Stateful<Div>,
    selected: Option<T>,
    items: Vec<FieldControlItem<RadioItem<T>>>,
    disabled: bool,
    read_only: bool,
    keyboard_policy: RadioKeyboardPolicy,
    change: Option<SelectionHandler<T>>,
    field: Option<FieldControlBinding>,
}

impl<T: Clone + Eq + 'static> RadioGroup<T> {
    pub fn new(id: impl Into<ElementId>, selected: Option<T>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            selected,
            items: Vec::new(),
            disabled: false,
            read_only: false,
            keyboard_policy: RadioKeyboardPolicy::Native,
            change: None,
            field: None,
        }
    }

    pub fn item(mut self, item: impl Into<FieldControlItem<RadioItem<T>>>) -> Self {
        let item = item.into();
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.control().value == item.control().value),
            "RadioGroup {}: duplicate option value",
            self.id
        );
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.control().control.id == item.control().control.id),
            "RadioGroup {}: duplicate item id {}",
            self.id,
            item.control().control.id
        );
        self.items.push(item);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Chooses explicit extended activation without changing the native default.
    pub fn keyboard_policy(mut self, policy: RadioKeyboardPolicy) -> Self {
        self.keyboard_policy = policy;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }

    pub fn on_change(mut self, change: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}

impl<T: Clone + Eq + 'static> Styled for RadioGroup<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl<T: Clone + Eq + 'static> RenderOnce for RadioGroup<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= fieldset::controls_disabled(window);
        let (_, entries) = choice_entries(
            self.id.clone(),
            self.items.iter().map(|item| {
                (
                    item.control().control.id.clone(),
                    item.control().value.clone(),
                    self.disabled || item.disabled(),
                )
            }),
            window,
            cx,
        );
        let entries = with_choice_focus(&entries, self.items.iter().map(|item| item.control().control.focus.clone()));
        let tab_entry = entries
            .iter()
            .position(|item| !item.disabled && self.selected.as_ref() == Some(&item.value))
            .or_else(|| entries.iter().position(|item| !item.disabled));
        let children = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                item.map_control(|mut control| {
                    control.control.disabled |= entries[index].disabled;
                    control.control.field = self.field.as_ref().map(FieldControlBinding::for_item);
                    control.prepared = Some(RadioItemState {
                        entries: entries.clone(),
                        index,
                        tab_entry,
                        selected: self.selected.clone(),
                        read_only: self.read_only,
                        keyboard_policy: self.keyboard_policy,
                        change: self.change.clone(),
                    });
                    control
                })
                .into_any_element()
            })
            .collect::<Vec<_>>();
        self.element
            .role(Role::RadioGroup)
            .aria_read_only(self.read_only)
            .children(children)
    }
}

#[cfg(test)]
mod test_support {
    pub(crate) fn draw(cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }
    pub(crate) fn key(cx: &mut gpui::VisualTestContext, key: &str) {
        let keystroke = gpui::Keystroke::parse(key).unwrap();
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        draw(cx);
    }
    pub(crate) fn click(cx: &mut gpui::VisualTestContext, selector: &'static str) {
        let position = cx
            .debug_bounds(selector)
            .expect("control bounds must exist")
            .center();
        cx.simulate_click(position, gpui::Modifiers::default());
        draw(cx);
    }
}

#[cfg(test)]
mod radio_keyboard_policy_tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, px};

    struct RadioPolicyView {
        policy: RadioKeyboardPolicy,
        selected: Option<u8>,
        read_only: bool,
        disabled: bool,
        reject: bool,
        changes: usize,
        focus: [FocusHandle; 5],
    }

    impl RadioPolicyView {
        fn new(policy: RadioKeyboardPolicy, cx: &mut Context<Self>) -> Self {
            Self {
                policy,
                selected: Some(1),
                read_only: false,
                disabled: false,
                reject: false,
                changes: 0,
                focus: std::array::from_fn(|_| cx.focus_handle()),
            }
        }
    }

    impl Render for RadioPolicyView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut group = RadioGroup::new("policy-radio", self.selected)
                .keyboard_policy(self.policy)
                .read_only(self.read_only)
                .disabled(self.disabled)
                .flex()
                .flex_col()
                .on_change(cx.listener(|this, value: &u8, _, cx| {
                    this.changes += 1;
                    if !this.reject {
                        this.selected = Some(*value);
                    }
                    cx.notify();
                }));
            for index in 0..5usize {
                group = group.item(
                    RadioItem::new(("policy-item", index), index as u8)
                        .track_focus(&self.focus[index])
                        .disabled(index % 2 == 0)
                        .size(px(30.))
                        .child(format!("Option {index}")),
                );
            }
            div().tab_group().child(group)
        }
    }

    fn focus_item(
        view: &gpui::Entity<RadioPolicyView>,
        index: usize,
        cx: &mut gpui::VisualTestContext,
    ) {
        let focus = view.read_with(cx, |view, _| view.focus[index].clone());
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
            focus.focus(window, cx);
            window.draw(cx).clear(cx);
        });
    }

    #[gpui::test]
    fn radio_extended_keys_select_enabled_boundaries_and_current_item(cx: &mut TestAppContext) {
        let (view, cx) =
            cx.add_window_view(|_, cx| RadioPolicyView::new(RadioKeyboardPolicy::Extended, cx));
        focus_item(&view, 1, cx);
        test_support::key(cx, "end");
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert_eq!(view.selected, Some(3));
            assert!(view.focus[3].is_focused(window));
        });
        test_support::key(cx, "home");
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert_eq!(view.selected, Some(1));
            assert!(view.focus[1].is_focused(window));
        });
        focus_item(&view, 3, cx);
        test_support::key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| (view.selected, view.changes)),
            (Some(3), 3)
        );
        test_support::key(cx, "enter");
        assert_eq!(view.read_with(cx, |view, _| view.changes), 3);
        test_support::key(cx, "right");
        assert_eq!(view.read_with(cx, |view, _| view.selected), Some(1));
    }

    #[gpui::test]
    fn radio_native_policy_retains_base_ui_home_end_and_enter_behavior(cx: &mut TestAppContext) {
        assert_eq!(
            RadioGroup::new("default-radio", None::<u8>).keyboard_policy,
            RadioKeyboardPolicy::Native
        );
        let (view, cx) =
            cx.add_window_view(|_, cx| RadioPolicyView::new(RadioKeyboardPolicy::Native, cx));
        focus_item(&view, 3, cx);
        for key in ["home", "end", "enter"] {
            test_support::key(cx, key);
        }
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert_eq!((view.selected, view.changes), (Some(1), 0));
            assert!(view.focus[3].is_focused(window));
        });
        test_support::key(cx, "space");
        assert_eq!(view.read_with(cx, |view, _| view.selected), Some(3));
    }

    #[gpui::test]
    fn radio_extended_policy_preserves_read_only_and_disabled_contracts(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = RadioPolicyView::new(RadioKeyboardPolicy::Extended, cx);
            view.read_only = true;
            view
        });
        focus_item(&view, 1, cx);
        test_support::key(cx, "end");
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert_eq!((view.selected, view.changes), (Some(1), 0));
            assert!(view.focus[3].is_focused(window));
        });
        test_support::key(cx, "enter");
        assert_eq!(view.read_with(cx, |view, _| view.changes), 0);
        view.update(cx, |view, cx| {
            view.read_only = false;
            view.disabled = true;
            cx.notify();
        });
        test_support::draw(cx);
        for key in ["home", "end", "enter", "space"] {
            test_support::key(cx, key);
        }
        assert_eq!(
            view.read_with(cx, |view, _| (view.selected, view.changes)),
            (Some(1), 0)
        );
    }

    #[gpui::test]
    fn radio_extended_policy_does_not_mutate_rejected_controlled_values(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = RadioPolicyView::new(RadioKeyboardPolicy::Extended, cx);
            view.reject = true;
            view
        });
        focus_item(&view, 1, cx);
        test_support::key(cx, "end");
        test_support::key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| (view.selected, view.changes)),
            (Some(1), 2)
        );
    }

    struct MeasuredRadioView {
        bounds: Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    }

    impl Render for MeasuredRadioView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let observed = self.bounds.clone();
            RadioGroup::new("measured-group", Some(0u8)).item(
                RadioItem::new("measured-row", 0u8)
                    .p(px(7.))
                    .w(px(140.))
                    .h(px(48.))
                    .child("Option")
                    .on_prepainted(move |bounds, _, _| observed.set(Some(bounds))),
            )
        }
    }

    #[gpui::test]
    fn radio_prepaint_callback_reports_caller_overridden_row_geometry(cx: &mut TestAppContext) {
        let bounds = Rc::new(std::cell::Cell::new(None));
        let (_, cx) = cx.add_window_view(|_, _| MeasuredRadioView {
            bounds: bounds.clone(),
        });
        test_support::draw(cx);
        let bounds = bounds
            .get()
            .expect("The radio row must report its border box");
        assert_eq!(bounds.size, gpui::size(px(140.), px(48.)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render, TestAppContext, point, px,
    };
    use std::{cell::Cell, rc::Rc};

    struct RadioControls {
        selected: Option<u8>,
        read_only: bool,
        disabled: bool,
        reject: bool,
        changes: usize,
        after_clicks: usize,
    }

    impl Render for RadioControls {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("controls")
                .tab_group()
                .child(Button::new("before").size(px(40.)).child("Before"))
                .child(
                    RadioGroup::new("choices", self.selected)
                        .read_only(self.read_only)
                        .disabled(self.disabled)
                        .accessibility_label("Choices")
                        .item(RadioItem::new("first", 0).size(px(40.)).child("First"))
                        .item(
                            RadioItem::new("disabled", 1)
                                .disabled(true)
                                .size(px(40.))
                                .child("Disabled"),
                        )
                        .item(RadioItem::new("last", 2).size(px(40.)).child("Last"))
                        .on_change(cx.listener(|this, value: &u8, _, cx| {
                            this.changes += 1;
                            if !this.reject {
                                this.selected = Some(*value);
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("after")
                        .size(px(40.))
                        .child("After")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.after_clicks += 1;
                            cx.notify();
                        })),
                )
        }
    }

    fn press_key(cx: &mut gpui::VisualTestContext, key: &str) {
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }

    gpui::actions!(radio_ancestor_test, [RadioAncestorShortcut]);

    struct RadioAncestor {
        controls: gpui::Entity<RadioControls>,
        shortcuts: Rc<Cell<usize>>,
    }

    impl Render for RadioAncestor {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let shortcuts = self.shortcuts.clone();
            div()
                .key_context("RadioAncestor")
                .on_action(move |_: &RadioAncestorShortcut, _, _| {
                    shortcuts.set(shortcuts.get() + 1);
                })
                .child(self.controls.clone())
        }
    }

    #[gpui::test]
    fn radio_owns_arrow_actions_before_ancestor_bindings(cx: &mut TestAppContext) {
        use gpui::AppContext as _;
        let controls = cx.new(|_| RadioControls {
            selected: Some(0),
            read_only: false,
            disabled: false,
            reject: false,
            changes: 0,
            after_clicks: 0,
        });
        let shortcuts = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|_, _| RadioAncestor {
            controls: controls.clone(),
            shortcuts: shortcuts.clone(),
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.focus_next(cx);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
            cx.bind_keys([
                gpui::KeyBinding::new("right", RadioAncestorShortcut, Some("RadioAncestor")),
                gpui::KeyBinding::new("left", RadioAncestorShortcut, Some("RadioAncestor")),
                gpui::KeyBinding::new("ctrl-k", RadioAncestorShortcut, Some("RadioAncestor")),
            ]);
        });
        press_key(cx, "right");
        cx.update(|_, cx| {
            assert_eq!(controls.read(cx).selected, Some(2));
            assert_eq!(shortcuts.get(), 0);
        });
        press_key(cx, "left");
        cx.update(|_, cx| assert_eq!(controls.read(cx).selected, Some(0)));
        press_key(cx, "ctrl-k");
        assert_eq!(shortcuts.get(), 1);
        controls.update(cx, |controls, cx| {
            controls.read_only = true;
            cx.notify();
        });
        test_support::draw(cx);
        press_key(cx, "right");
        cx.update(|_, cx| {
            assert_eq!(controls.read(cx).selected, Some(0));
            assert_eq!(controls.read(cx).changes, 2);
            assert_eq!(shortcuts.get(), 1);
        });
        controls.update(cx, |controls, cx| {
            controls.disabled = true;
            cx.notify();
        });
        test_support::draw(cx);
        press_key(cx, "left");
        cx.update(|_, cx| assert_eq!(controls.read(cx).selected, Some(0)));
        assert_eq!(shortcuts.get(), 2);
    }

    #[derive(IntoElement)]
    struct RadioReadOnlyProbe {
        read_only: bool,
        observed: Rc<Cell<Option<(bool, bool)>>>,
    }

    impl RenderOnce for RadioReadOnlyProbe {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            use gpui::Element as _;
            let element = RadioGroup::new("read-only-probe", Some(0u8))
                .read_only(self.read_only)
                .item(RadioItem::new("first", 0).child("First"))
                .render(window, cx)
                .into_element();
            let mut node = gpui::accesskit::Node::new(Role::Unknown);
            element.write_a11y_info(&mut node);
            assert_eq!(element.a11y_role(), Some(Role::RadioGroup));
            self.observed
                .set(Some((node.is_read_only(), node.is_disabled())));
            element
        }
    }

    struct RadioReadOnlyView {
        read_only: bool,
        observed: Rc<Cell<Option<(bool, bool)>>>,
    }

    impl Render for RadioReadOnlyView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            RadioReadOnlyProbe {
                read_only: self.read_only,
                observed: self.observed.clone(),
            }
        }
    }

    #[gpui::test]
    fn radio_group_exposes_read_only_without_disabling_the_group(cx: &mut TestAppContext) {
        let observed = Rc::new(Cell::new(None));
        let (view, cx) = cx.add_window_view(|_, _| RadioReadOnlyView {
            read_only: false,
            observed: observed.clone(),
        });
        for read_only in [false, true, false] {
            view.update(cx, |view, cx| {
                view.read_only = read_only;
                cx.notify();
            });
            test_support::draw(cx);
            assert_eq!(observed.get(), Some((read_only, false)));
        }
    }

    #[gpui::test]
    fn radio_selection_navigation_and_tab_boundary(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| RadioControls {
            selected: None,
            read_only: false,
            disabled: false,
            reject: false,
            changes: 0,
            after_clicks: 0,
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.focus_next(cx);
            window.focus_next(cx);
        });
        press_key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(0)));
        for (key, selected) in [("right", 2), ("down", 0), ("left", 2), ("up", 0)] {
            press_key(cx, key);
            cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(selected)));
        }
        for key in ["space", "enter", "ctrl-right"] {
            press_key(cx, key);
        }
        cx.simulate_click(point(px(10.), px(90.)), Modifiers::default());
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).changes, 5);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        press_key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after_clicks, 1));
        cx.update(|window, cx| {
            window.focus_prev(cx);
            window.draw(cx).clear(cx);
        });
        press_key(cx, "right");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(2)));
    }

    #[gpui::test]
    fn radio_read_only_disabled_and_controlled_rejection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| RadioControls {
            selected: Some(0),
            read_only: true,
            disabled: false,
            reject: false,
            changes: 0,
            after_clicks: 0,
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(50.)), Modifiers::default());
        press_key(cx, "right");
        press_key(cx, "space");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).selected, Some(0));
            assert_eq!(view.read(cx).changes, 0);
            view.update(cx, |this, cx| {
                this.read_only = false;
                this.reject = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        press_key(cx, "space");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).selected, Some(0));
            assert_eq!(view.read(cx).changes, 1);
            view.update(cx, |this, cx| {
                this.disabled = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        press_key(cx, "left");
        press_key(cx, "space");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).changes, 1);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        press_key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after_clicks, 1));
    }

    struct Controls {
        clicks: Rc<Cell<usize>>,
        parent_clicks: Rc<Cell<usize>>,
    }
    impl Render for Controls {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            let parent_clicks = self.parent_clicks.clone();
            div()
                .id("parent")
                .tab_group()
                .size(px(200.))
                .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                .child(
                    Button::new("enabled")
                        .size(px(50.))
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                )
                .child(
                    Button::new("disabled")
                        .disabled(true)
                        .size(px(50.))
                        .on_click(|_, _, _| panic!("disabled button activated")),
                )
        }
    }

    #[test]
    fn checkbox_transition_and_accessibility_values() {
        assert_eq!(CheckState::Mixed.toggled(), CheckState::Checked);
        assert_eq!(CheckState::Unchecked.toggled(), CheckState::Checked);
        assert_eq!(CheckState::Checked.toggled(), CheckState::Unchecked);
        assert_eq!(CheckState::Mixed.accessibility_value(), Toggled::Mixed);
    }

    struct SwitchControls {
        checked: bool,
        read_only: bool,
        disabled: bool,
        reject: bool,
        changes: usize,
        after_clicks: usize,
    }

    impl Render for SwitchControls {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("switch-group")
                .tab_group()
                .child(
                    Switch::new("switch", self.checked)
                        .read_only(self.read_only)
                        .disabled(self.disabled)
                        .size(px(50.))
                        .accessibility_label("Notifications")
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.changes += 1;
                            if !this.reject {
                                this.checked = *checked;
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("after-switch")
                        .size(px(50.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.after_clicks += 1;
                            cx.notify();
                        })),
                )
        }
    }

    #[gpui::test]
    fn switch_pointer_keyboard_and_controlled_rejection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| SwitchControls {
            checked: false,
            read_only: false,
            disabled: false,
            reject: false,
            changes: 0,
            after_clicks: 0,
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        cx.update(|window, cx| {
            assert!(view.read(cx).checked);
            assert_eq!(view.read(cx).changes, 1);
            window.draw(cx).clear(cx);
        });
        press_key(cx, "space");
        cx.update(|_, cx| assert!(!view.read(cx).checked));
        press_key(cx, "enter");
        cx.update(|window, cx| {
            assert!(view.read(cx).checked);
            assert_eq!(view.read(cx).changes, 3);
            view.update(cx, |this, cx| {
                this.reject = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        press_key(cx, "space");
        cx.update(|_, cx| {
            assert!(view.read(cx).checked);
            assert_eq!(view.read(cx).changes, 4);
        });
    }

    #[gpui::test]
    fn switch_read_only_and_disabled_tab_boundary(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| SwitchControls {
            checked: true,
            read_only: true,
            disabled: false,
            reject: false,
            changes: 0,
            after_clicks: 0,
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        press_key(cx, "space");
        press_key(cx, "enter");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).changes, 0);
            assert!(window.focused(cx).is_some());
            view.update(cx, |this, cx| {
                this.disabled = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        press_key(cx, "space");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).changes, 0);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        press_key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after_clicks, 1));
    }

    #[gpui::test]
    fn switch_exposes_role_label_and_checked_state(cx: &mut TestAppContext) {
        use gpui::Element as _;
        let (_, cx) = cx.add_window_view(|_, _| SwitchControls {
            checked: false,
            read_only: false,
            disabled: false,
            reject: false,
            changes: 0,
            after_clicks: 0,
        });
        cx.update(|window, cx| {
            let focus = cx.focus_handle();
            for checked in [false, true] {
                let mut node = gpui::accesskit::Node::new(Role::Unknown);
                let element = Switch::new("semantics", checked)
                    .track_focus(&focus)
                    .accessibility_label("Notifications")
                    .render(window, cx)
                    .into_element();
                assert_eq!(element.a11y_role(), Some(Role::Switch));
                element.write_a11y_info(&mut node);
                assert_eq!(node.label(), Some("Notifications"));
                assert_eq!(
                    node.toggled(),
                    Some(if checked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                );
            }
        });
    }

    struct CheckboxControls {
        state: CheckState,
        changes: Rc<Cell<usize>>,
        disabled: bool,
        reject: bool,
    }
    impl Render for CheckboxControls {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("checkbox-group")
                .tab_group()
                .child(
                    Checkbox::new("checkbox", self.state)
                        .disabled(self.disabled)
                        .size(px(50.))
                        .accessibility_label("Choice")
                        .on_change(cx.listener(|this, value: &CheckState, _, cx| {
                            if !this.reject {
                                this.state = *value;
                            }
                            this.changes.set(this.changes.get() + 1);
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("disabled-checkbox", CheckState::Checked)
                        .disabled(true)
                        .size(px(50.))
                        .on_change(|_, _, _| panic!("disabled checkbox changed")),
                )
        }
    }

    #[gpui::test]
    fn checkbox_pointer_space_enter_and_disabled(cx: &mut TestAppContext) {
        let changes = Rc::new(Cell::new(0));
        let (view, cx) = cx.add_window_view({
            let changes = changes.clone();
            move |_, _| CheckboxControls {
                state: CheckState::Mixed,
                changes,
                disabled: false,
                reject: false,
            }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        assert_eq!(changes.get(), 1);
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).state, CheckState::Checked);
            window.draw(cx).clear(cx);
        });
        for (key, expected) in [("enter", 1), ("space", 2)] {
            let keystroke = Keystroke::parse(key).unwrap();
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(KeyUpEvent { keystroke });
            assert_eq!(changes.get(), expected);
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).state, CheckState::Unchecked));
        cx.simulate_click(point(px(10.), px(60.)), Modifiers::default());
        assert_eq!(changes.get(), 2);
    }

    #[gpui::test]
    fn checkbox_rejection_and_dynamic_disabled_preserve_value_and_focus(cx: &mut TestAppContext) {
        let changes = Rc::new(Cell::new(0));
        let (view, cx) = cx.add_window_view(|_, _| CheckboxControls {
            state: CheckState::Mixed,
            changes: changes.clone(),
            disabled: false,
            reject: true,
        });
        cx.update(|w, cx| {
            w.activate_window();
            w.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).state, CheckState::Mixed);
            w.draw(cx).clear(cx);
        });
        assert_eq!(changes.get(), 1);
        let focus = cx.update(|w, cx| w.focused(cx));
        assert!(focus.is_some());
        view.update(cx, |v, cx| {
            v.disabled = true;
            v.reject = false;
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        for key in ["enter", "space"] {
            cx.simulate_key_press(key);
        }
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).state, CheckState::Mixed);
            assert_eq!(w.focused(cx), focus);
        });
        assert_eq!(changes.get(), 1);
        view.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_key_press("space");
        cx.update(|_, cx| assert_eq!(view.read(cx).state, CheckState::Checked));
        assert_eq!(changes.get(), 2);
    }

    #[gpui::test]
    fn pointer_keyboard_and_disabled_activation(cx: &mut TestAppContext) {
        let clicks = Rc::new(Cell::new(0));
        let parent_clicks = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view({
            let clicks = clicks.clone();
            let parent_clicks = parent_clicks.clone();
            move |_, _| Controls {
                clicks,
                parent_clicks,
            }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        assert_eq!(clicks.get(), 1);
        for key in ["enter", "space"] {
            let keystroke = Keystroke::parse(key).unwrap();
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(KeyUpEvent { keystroke });
        }
        assert_eq!(clicks.get(), 3);
        cx.simulate_click(point(px(10.), px(60.)), Modifiers::default());
        assert_eq!(clicks.get(), 3);
        assert_eq!(parent_clicks.get(), 0);
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        let keystroke = Keystroke::parse("enter").unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
        assert_eq!(clicks.get(), 4);
    }
    struct IndependentFocus {
        disabled_button: FocusHandle,
        after: FocusHandle,
    }
    impl Render for IndependentFocus {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let trigger = |id| {
                Button::new(id)
                    .disabled(true)
                    .focusable_when_disabled(true)
                    .size(px(20.))
            };
            div()
                .id("independent-focus")
                .tab_group()
                .child(
                    trigger("button")
                        .track_focus(&self.disabled_button)
                        .on_click(|_, _, _| panic!("disabled button activated")),
                )
                .child(Toggle::new("toggle", false).disabled(true).size(px(20.)))
                .child(
                    Checkbox::new("checkbox", CheckState::Unchecked)
                        .disabled(true)
                        .size(px(20.)),
                )
                .child(Switch::new("switch", false).disabled(true).size(px(20.)))
                .child(
                    RadioGroup::new("radio", None::<u8>)
                        .disabled(true)
                        .item(RadioItem::new("radio-item", 0).size(px(20.))),
                )
                .child(
                    Tabs::new("tabs", None::<u8>)
                        .disabled(true)
                        .item(TabItem::new("tab-item", 0, trigger("tab-trigger"), div())),
                )
                .child(Collapsible::new(
                    "disclosure",
                    false,
                    trigger("disclosure-trigger"),
                    CollapsiblePanel::new(PanelRetention::Unmount),
                ))
                .child(
                    Accordion::new("accordion", Selection::<u8>::Single(None)).item(
                        AccordionItem::new(
                            "accordion-item",
                            0,
                            trigger("accordion-trigger"),
                            CollapsiblePanel::new(PanelRetention::Unmount),
                        ),
                    ),
                )
                .child(
                    ToggleGroup::new("toggles", Selection::<u8>::Single(None))
                        .disabled(true)
                        .item(ToggleGroupItem::new("toggle-item", 0).size(px(20.))),
                )
                .child(
                    Toolbar::new("toolbar")
                        .disabled(true)
                        .item(trigger("toolbar-button"))
                        .item(Toggle::new("toolbar-toggle", false).size(px(20.))),
                )
                .child(
                    CheckboxGroup::new("checkboxes", vec![0u8])
                        .disabled(true)
                        .parent(CheckboxGroupParent::new("all-checkboxes"))
                        .item(CheckboxGroupItem::new("checkbox-value", 0u8).size(px(20.))),
                )
                .child(Button::new("after").track_focus(&self.after).size(px(20.)))
        }
    }
    #[gpui::test]
    fn button_disabled_focus_policy_does_not_leak_into_other_components(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| IndependentFocus {
            disabled_button: cx.focus_handle(),
            after: cx.focus_handle(),
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        cx.update(|window, cx| assert!(view.read(cx).disabled_button.is_focused(window)));
        press_key(cx, "enter");
        press_key(cx, "space");
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        cx.update(|window, cx| {
            assert!(
                view.read(cx).after.is_focused(window),
                "a component inherited Button's disabled-focus policy"
            )
        });
        cx.update(|window, cx| {
            window.focus_prev(cx);
            window.draw(cx).clear(cx);
        });
        cx.update(|window, cx| assert!(view.read(cx).disabled_button.is_focused(window)));
    }

    struct IndependentActivation {
        component: u8,
        changes: usize,
    }
    impl IndependentActivation {
        fn changed<T>(&mut self, _: &T, _: &mut Window, cx: &mut Context<Self>) {
            self.changes += 1;
            cx.notify();
        }
    }
    impl Render for IndependentActivation {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let trigger = |id| Button::new(id).size(px(40.));
            let control = match self.component {
                0 => Toggle::new("toggle", false)
                    .size(px(40.))
                    .on_change(cx.listener(Self::changed))
                    .into_any_element(),
                1 => Switch::new("switch", false)
                    .size(px(40.))
                    .on_change(cx.listener(Self::changed))
                    .into_any_element(),
                2 => Collapsible::new(
                    "disclosure",
                    false,
                    trigger("trigger"),
                    CollapsiblePanel::new(PanelRetention::Unmount),
                )
                .on_open_change(cx.listener(Self::changed))
                .into_any_element(),
                3 => Accordion::new("accordion", Selection::<u8>::Single(None))
                    .item(AccordionItem::new(
                        "item",
                        0,
                        trigger("trigger"),
                        CollapsiblePanel::new(PanelRetention::Unmount),
                    ))
                    .on_change(cx.listener(Self::changed))
                    .into_any_element(),
                4 => Tabs::new("tabs", None::<u8>)
                    .list(div().flex())
                    .item(TabItem::new("first", 0, trigger("first-trigger"), div()))
                    .item(TabItem::new("second", 1, trigger("second-trigger"), div()))
                    .on_change(cx.listener(Self::changed))
                    .into_any_element(),
                5 => ToggleGroup::new("toggles", Selection::<u8>::Single(None))
                    .item(ToggleGroupItem::new("item", 0).size(px(40.)))
                    .on_change(cx.listener(Self::changed))
                    .into_any_element(),
                6 => Toolbar::new("toolbar")
                    .item(trigger("action").on_click(cx.listener(Self::changed)))
                    .into_any_element(),
                _ => panic!("unexpected activation probe {}", self.component),
            };
            div().id("activation-root").tab_group().child(control)
        }
    }
    #[gpui::test]
    fn component_enter_activation_is_independent_of_public_button_rendering(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| IndependentActivation {
            component: 0,
            changes: 0,
        });
        for component in 0..=6 {
            view.update(cx, |view, cx| {
                view.component = component;
                view.changes = 0;
                cx.notify();
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
            cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
            if component == 4 {
                press_key(cx, "right");
            }
            press_key(cx, "enter");
            cx.update(|_, cx| {
                assert_eq!(
                    view.read(cx).changes,
                    2,
                    "component {component} did not own its activation policy"
                )
            });
        }
    }
    struct InteractionStyles {
        disabled: bool,
        observed: Rc<Cell<gpui::Hsla>>,
    }
    impl Render for InteractionStyles {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let observed = self.observed.clone();
            Button::new("styled")
                .disabled(self.disabled)
                .size(px(40.))
                .text_color(gpui::rgb(0x0000ff))
                .hover(|style| style.text_color(gpui::rgb(0x00ff00)))
                .active(|style| style.text_color(gpui::rgb(0xff0000)))
                .child(
                    gpui::canvas(
                        |_, _, _| (),
                        move |_, (), window, _| observed.set(window.text_style().color),
                    )
                    .size_full(),
                )
        }
    }
    #[gpui::test]
    fn interaction_styles_follow_pointer_state_and_stop_when_disabled(cx: &mut TestAppContext) {
        let observed = Rc::new(Cell::new(gpui::black()));
        let (view, cx) = cx.add_window_view({
            let observed = observed.clone();
            move |_, _| InteractionStyles {
                disabled: false,
                observed,
            }
        });
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            })
        };
        draw(cx);
        cx.simulate_mouse_move(point(px(80.), px(80.)), None, Modifiers::default());
        draw(cx);
        assert_eq!(observed.get(), gpui::Hsla::from(gpui::rgb(0x0000ff)));
        cx.simulate_mouse_move(point(px(10.), px(10.)), None, Modifiers::default());
        draw(cx);
        assert_eq!(observed.get(), gpui::Hsla::from(gpui::rgb(0x00ff00)));
        cx.simulate_mouse_down(
            point(px(10.), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        assert_eq!(observed.get(), gpui::Hsla::from(gpui::rgb(0xff0000)));
        cx.simulate_mouse_up(
            point(px(10.), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        assert_eq!(observed.get(), gpui::Hsla::from(gpui::rgb(0x00ff00)));
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_mouse_down(
            point(px(10.), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        assert_eq!(observed.get(), gpui::Hsla::from(gpui::rgb(0x0000ff)));
    }

    gpui::actions!(roving_owner_fixture, [RovingAncestor, RovingShortcut]);
    #[derive(Clone, Copy)]
    enum RovingCase {
        ManualTabs,
        AutomaticTabs,
        ToggleGroup,
    }
    struct RovingOwnerFixture {
        kind: RovingCase,
        orientation: gpui::Orientation,
        selected: Option<u8>,
        changes: usize,
        ancestor: usize,
        shortcuts: usize,
    }
    impl Render for RovingOwnerFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let change = cx.listener(|view, value: &u8, _, cx| {
                view.selected = Some(*value);
                view.changes += 1;
                cx.notify();
            });
            let content = match self.kind {
                RovingCase::ManualTabs | RovingCase::AutomaticTabs => {
                    let mut tabs = Tabs::new("tabs", self.selected)
                        .orientation(self.orientation)
                        .activation(match self.kind {
                            RovingCase::ManualTabs => TabActivation::Manual,
                            RovingCase::AutomaticTabs => TabActivation::Automatic,
                            RovingCase::ToggleGroup => unreachable!(),
                        })
                        .list(div().flex())
                        .on_change(move |value, window, cx| change(value, window, cx));
                    for value in 0u8..3 {
                        let mut button = Button::new(("tab", value as usize))
                            .size(px(40.))
                            .accessibility_label(format!("Entry {value}"));
                        button.control.element = button
                            .control
                            .element
                            .debug_selector(move || format!("owner-{value}"));
                        tabs = tabs.item(
                            TabItem::new(("item", value as usize), value, button, div())
                                .disabled(value == 1),
                        );
                    }
                    tabs.into_any_element()
                }
                RovingCase::ToggleGroup => {
                    let mut group = ToggleGroup::new("toggles", Selection::Single(self.selected))
                        .orientation(self.orientation)
                        .flex()
                        .on_change(cx.listener(|view, value: &Selection<u8>, _, cx| {
                            let Selection::Single(value) = value else {
                                unreachable!()
                            };
                            view.selected = *value;
                            view.changes += 1;
                            cx.notify();
                        }));
                    for value in 0u8..3 {
                        let item = ToggleGroupItem::new(("toggle", value as usize), value)
                            .size(px(40.))
                            .disabled(value == 1)
                            .child(
                                div()
                                    .size(px(30.))
                                    .debug_selector(move || format!("owner-{value}")),
                            );
                        group = group.item(item);
                    }
                    group.into_any_element()
                }
            };
            let mut after = Button::new("after-roving").size(px(40.));
            after.control.element = after
                .control
                .element
                .debug_selector(|| "after-roving".into());
            div()
                .key_context("RovingOwnerFixture")
                .on_action(cx.listener(|view, _: &RovingAncestor, _, cx| {
                    view.ancestor += 1;
                    cx.notify();
                }))
                .on_action(cx.listener(|view, _: &RovingShortcut, _, cx| {
                    view.shortcuts += 1;
                    cx.notify();
                }))
                .child(content)
                .child(after)
        }
    }
    #[gpui::test]
    fn roving_controls_own_only_focused_orientation_keys_before_ancestor_bindings(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys(
                ["left", "right", "up", "down", "home", "end"].map(|key| {
                    gpui::KeyBinding::new(key, RovingAncestor, Some("RovingOwnerFixture"))
                }),
            );
            cx.bind_keys([gpui::KeyBinding::new(
                "ctrl-k",
                RovingShortcut,
                Some("RovingOwnerFixture"),
            )]);
        });
        for kind in [
            RovingCase::ManualTabs,
            RovingCase::AutomaticTabs,
            RovingCase::ToggleGroup,
        ] {
            for orientation in [gpui::Orientation::Horizontal, gpui::Orientation::Vertical] {
                let (view, cx) = cx.add_window_view(|_, _| RovingOwnerFixture {
                    kind,
                    orientation,
                    selected: Some(0),
                    changes: 0,
                    ancestor: 0,
                    shortcuts: 0,
                });
                test_support::draw(cx);
                test_support::click(cx, "owner-2");
                let last = cx.update(|window, cx| window.focused(cx).unwrap());
                test_support::click(cx, "owner-0");
                let first = cx.update(|window, cx| window.focused(cx).unwrap());
                let initial_changes = view.read_with(cx, |view, _| view.changes);
                test_support::key(
                    cx,
                    if orientation == gpui::Orientation::Horizontal {
                        "right"
                    } else {
                        "down"
                    },
                );
                cx.update(|window, cx| {
                    assert_eq!(
                        window.focused(cx),
                        Some(last.clone()),
                        "owned arrow must skip disabled entry before ancestor actions"
                    )
                });
                let expected = if matches!(kind, RovingCase::AutomaticTabs) {
                    Some(2)
                } else {
                    Some(0)
                };
                assert_eq!(view.read_with(cx, |view, _| view.selected), expected);
                if !matches!(kind, RovingCase::AutomaticTabs) {
                    assert_eq!(view.read_with(cx, |view, _| view.changes), initial_changes);
                }
                test_support::key(cx, "home");
                cx.update(|window, cx| assert_eq!(window.focused(cx), Some(first)));
                test_support::key(cx, "end");
                cx.update(|window, cx| assert_eq!(window.focused(cx), Some(last.clone())));
                assert_eq!(view.read_with(cx, |view, _| view.ancestor), 0);
                test_support::key(
                    cx,
                    if orientation == gpui::Orientation::Horizontal {
                        "down"
                    } else {
                        "right"
                    },
                );
                assert_eq!(view.read_with(cx, |view, _| view.ancestor), 1);
                test_support::key(cx, "ctrl-k");
                assert_eq!(view.read_with(cx, |view, _| view.shortcuts), 1);
                test_support::click(cx, "after-roving");
                test_support::key(cx, "home");
                assert_eq!(
                    view.read_with(cx, |view, _| view.ancestor),
                    2,
                    "unrelated focused button keeps ancestor navigation binding"
                );
            }
        }
    }
    #[derive(IntoElement)]
    struct SwitchReadOnlyProbe {
        read_only: bool,
        observed: Rc<Cell<Option<(bool, bool)>>>,
    }
    impl RenderOnce for SwitchReadOnlyProbe {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            use gpui::Element as _;
            let element = Switch::new("switch-read-only-probe", true)
                .read_only(self.read_only)
                .accessibility_label("Notifications")
                .render(window, cx)
                .into_element();
            let mut node = gpui::accesskit::Node::new(Role::Unknown);
            element.write_a11y_info(&mut node);
            assert_eq!(element.a11y_role(), Some(Role::Switch));
            assert_eq!(node.label(), Some("Notifications"));
            assert_eq!(node.toggled(), Some(Toggled::True));
            self.observed
                .set(Some((node.is_read_only(), node.is_disabled())));
            element
        }
    }
    struct SwitchReadOnlyFixture {
        read_only: bool,
        observed: Rc<Cell<Option<(bool, bool)>>>,
    }
    impl Render for SwitchReadOnlyFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            SwitchReadOnlyProbe {
                read_only: self.read_only,
                observed: self.observed.clone(),
            }
        }
    }
    #[gpui::test]
    fn switch_read_only_is_exposed_without_disabling_the_control(cx: &mut TestAppContext) {
        let observed = Rc::new(Cell::new(None));
        let (view, cx) = cx.add_window_view(|_, _| SwitchReadOnlyFixture {
            read_only: false,
            observed: observed.clone(),
        });
        for read_only in [false, true, false] {
            view.update(cx, |view, cx| {
                view.read_only = read_only;
                cx.notify();
            });
            test_support::draw(cx);
            assert_eq!(observed.get(), Some((read_only, false)));
        }
    }
}

#[cfg(test)]
mod color_scheme_tests {
    use super::*;
    use gpui::AppContext;
    use gpui::{Context, Entity, Render, TestAppContext, VisualTestContext, canvas, deferred, px};
    use std::cell::RefCell;

    #[derive(Default, Debug, PartialEq, Eq)]
    struct Observed {
        render: Option<ColorScheme>,
        prepaint: Option<ColorScheme>,
        paint: Option<ColorScheme>,
    }
    struct Probe {
        observed: Rc<RefCell<Observed>>,
        renders: usize,
        value: String,
    }
    impl Render for Probe {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            self.observed.borrow_mut().render = Some(ColorScheme::current(window, cx));
            let prepaint = self.observed.clone();
            let paint = self.observed.clone();
            canvas(
                move |_, window, cx| {
                    prepaint.borrow_mut().prepaint = Some(ColorScheme::current(window, cx));
                },
                move |_, (), window, cx| {
                    paint.borrow_mut().paint = Some(ColorScheme::current(window, cx));
                },
            )
            .size_full()
        }
    }
    fn probe(cx: &mut App, observed: Rc<RefCell<Observed>>) -> Entity<Probe> {
        cx.new(|_| Probe {
            observed,
            renders: 0,
            value: "retained value".into(),
        })
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    fn assert_scheme(observed: &RefCell<Observed>, scheme: ColorScheme) {
        assert_eq!(
            *observed.borrow(),
            Observed {
                render: Some(scheme),
                prepaint: Some(scheme),
                paint: Some(scheme),
            }
        );
    }
    #[test]
    fn system_appearance_maps_to_light_or_dark_without_a_palette() {
        use gpui::WindowAppearance::*;
        for (appearance, expected) in [
            (Light, ColorScheme::Light),
            (VibrantLight, ColorScheme::Light),
            (Dark, ColorScheme::Dark),
            (VibrantDark, ColorScheme::Dark),
        ] {
            assert_eq!(ColorScheme::from(appearance), expected);
        }
    }
    #[gpui::test]
    fn global_override_updates_existing_windows_and_clears_to_each_window_appearance(
        cx: &mut TestAppContext,
    ) {
        let one = Rc::new(RefCell::new(Observed::default()));
        let two = Rc::new(RefCell::new(Observed::default()));
        let mut other_window_cx = cx.clone();
        let (_, first) = cx.add_window_view(|_, _| Probe {
            observed: one.clone(),
            renders: 0,
            value: String::new(),
        });
        let (_, second) = other_window_cx.add_window_view(|_, _| Probe {
            observed: two.clone(),
            renders: 0,
            value: String::new(),
        });
        draw(first);
        draw(second);
        first.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
        first.run_until_parked();
        second.run_until_parked();
        assert_scheme(&one, ColorScheme::Dark);
        assert_scheme(&two, ColorScheme::Dark);
        first.update(|_, cx| ColorScheme::set_override(None, cx));
        first.run_until_parked();
        second.run_until_parked();
        assert_scheme(&one, first.update(|w, _| w.appearance().into()));
        assert_scheme(&two, second.update(|w, _| w.appearance().into()));
    }
    #[derive(Clone, Copy)]
    enum Placement {
        Inline,
        Deferred,
        NestedDeferred,
    }
    struct CachedViews {
        child: Entity<Probe>,
        placement: Placement,
    }
    impl Render for CachedViews {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let child = self
                .child
                .clone()
                .cached(StyleRefinement::default().w(px(100.)).h(px(32.)));
            let child = match self.placement {
                Placement::Inline => child.into_any_element(),
                Placement::Deferred => deferred(child).into_any_element(),
                Placement::NestedDeferred => {
                    deferred(div().child(deferred(child))).into_any_element()
                }
            };
            child
        }
    }
    #[gpui::test]
    fn global_override_refreshes_cached_and_deferred_children_without_replacing_state(
        cx: &mut TestAppContext,
    ) {
        for placement in [
            Placement::Inline,
            Placement::Deferred,
            Placement::NestedDeferred,
        ] {
            let observed = Rc::new(RefCell::new(Observed::default()));
            cx.update(|cx| ColorScheme::set_override(Some(ColorScheme::Light), cx));
            let (root, cx) = cx.add_window_view(|_, cx| CachedViews {
                child: probe(cx, observed.clone()),
                placement,
            });
            draw(cx);
            assert_scheme(&observed, ColorScheme::Light);
            let child = root.read_with(cx, |r, _| r.child.clone());
            let initial_renders = child.read_with(cx, |v, _| v.renders);
            root.update(cx, |_, cx| cx.notify());
            draw(cx);
            assert_eq!(
                child.read_with(cx, |v, _| v.renders),
                initial_renders,
                "unchanged global discarded the child cache"
            );
            cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
            cx.run_until_parked();
            assert_scheme(&observed, ColorScheme::Dark);
            child.read_with(cx, |v, _| {
                assert_eq!(v.value, "retained value");
                assert_eq!(v.renders, initial_renders + 1);
            });
        }
    }
}

pub use popup::InertContent;
