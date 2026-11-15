use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Refineable, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Subscription, Window, div,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// When synchronous field validation runs. Submit uses FieldActions::validate,
/// then revalidates accepted value changes until reset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldValidationMode {
    OnSubmit,
    OnBlur,
    OnChange,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldErrorKind {
    ValueMissing,
    Custom,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldValidationError {
    pub kind: FieldErrorKind,
    pub message: SharedString,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldValidity {
    Unchecked,
    Valid,
    Invalid(Vec<FieldValidationError>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldState {
    pub disabled: bool,
    pub touched: bool,
    pub dirty: bool,
    pub filled: bool,
    pub focused: bool,
    pub validity: FieldValidity,
}
impl FieldState {
    pub fn invalid(&self) -> bool {
        matches!(self.validity, FieldValidity::Invalid(_))
    }
}
#[derive(Clone, Copy)]
enum Command {
    Validate,
    Reset,
}
#[derive(Clone)]
pub struct FieldActions {
    request: Rc<Cell<(u64, Command)>>,
}
impl FieldActions {
    pub fn new() -> Self {
        Self {
            request: Rc::new(Cell::new((0, Command::Reset))),
        }
    }
    pub fn validate(&self, window: &mut Window) {
        self.request(Command::Validate, window);
    }
    /// Clears interaction/validation state and treats the current application
    /// value as the new initial value. It does not write the application's value.
    pub fn reset(&self, window: &mut Window) {
        self.request(Command::Reset, window);
    }
    fn request(&self, command: Command, window: &mut Window) {
        self.request.set((
            self.request
                .get()
                .0
                .checked_add(1)
                .expect("Field action sequence exhausted"),
            command,
        ));
        window.refresh();
    }
}
impl Default for FieldActions {
    fn default() -> Self {
        Self::new()
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FieldLabelBehavior {
    Activate,
    Focus,
}

/// Integration contract shared by form controls, independent of their input policy.
/// Values remain application-owned. Binding only supplies field semantics,
/// interaction reporting, disabled state, and label focus targets.
pub trait FieldControl: IntoElement + 'static {
    type Value: Clone + PartialEq + 'static;
    fn field_value(&self) -> Self::Value;
    /// Compares the current value with the field baseline for dirty state only.
    /// Raw value changes still drive validation and submission independently.
    fn field_is_dirty(&self, current: &Self::Value, initial: &Self::Value) -> bool {
        current != initial
    }
    fn field_filled(&self) -> bool;
    fn field_disabled(&self) -> bool;
    fn field_requires_value(&self) -> bool {
        true
    }
    fn field_label_behavior(&self) -> FieldLabelBehavior;
    fn with_field(self, binding: FieldControlBinding) -> Self;
}
struct FocusTarget {
    focus: FocusHandle,
    activation: Option<super::Activation>,
    select: Option<crate::form::Interaction>,
}
type InteractionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Context passed to a FieldControl implementation. Custom controls use decorate
/// on their semantic node, register their enabled focus handles, and call
/// interacted when requesting a user value change.
#[derive(Clone)]
pub struct FieldControlBinding {
    disabled: bool,
    required: bool,
    invalid: bool,
    label: Option<SharedString>,
    description: SharedString,
    targets: Rc<RefCell<Vec<FocusTarget>>>,
    parent_targets: Vec<Rc<RefCell<Vec<FocusTarget>>>>,
    interaction: InteractionHandler,
    validation: InteractionHandler,
    submit: Option<InteractionHandler>,
}
impl FieldControlBinding {
    pub fn disabled(&self) -> bool {
        self.disabled
    }
    /// Reports the field's effective invalid state to the control's presentation.
    pub fn invalid(&self) -> bool {
        self.invalid
    }
    pub fn decorate(&self, element: Stateful<Div>) -> Stateful<Div> {
        let mut element = element
            .aria_required(self.required)
            .aria_invalid(self.invalid)
            .aria_disabled(self.disabled);
        if let Some(label) = &self.label {
            element = element.aria_labelled_by(label.clone());
        }
        if !self.description.is_empty() {
            element = element.aria_description(self.description.clone());
        }
        element
    }
    pub fn register_focus(&self, focus: &FocusHandle) {
        for targets in std::iter::once(&self.targets).chain(&self.parent_targets) {
            targets.borrow_mut().push(FocusTarget {
                focus: focus.clone(),
                activation: None,
                select: None,
            });
        }
    }
    /// Registers native text selection for invalid-field focus.
    pub fn register_text_selection(
        &self,
        focus: &FocusHandle,
        select: impl Fn(&mut Window, &mut App) + 'static,
    ) {
        let select: crate::form::Interaction = Rc::new(select);
        for targets in std::iter::once(&self.targets).chain(&self.parent_targets) {
            let mut targets = targets.borrow_mut();
            let target = targets
                .iter_mut()
                .find(|target| target.focus == *focus)
                .expect("register field focus before text selection");
            target.select = Some(select.clone());
        }
    }
    /// Enter requests the containing form's submission. Standalone controls
    /// request their own Field validation instead.
    pub fn submit_control(&self, window: &mut Window, cx: &mut App) {
        if let Some(submit) = &self.submit {
            submit(window, cx);
        } else {
            self.validate_control(window, cx);
        }
    }
    pub fn interacted(&self, window: &mut Window, cx: &mut App) {
        (self.interaction)(window, cx);
    }
    /// Requests validation after the application's latest value is reconciled.
    pub fn validate_control(&self, window: &mut Window, cx: &mut App) {
        (self.validation)(window, cx);
    }
    pub(crate) fn wrap_activation(&self, activate: super::Activation) -> super::Activation {
        let interaction = self.interaction.clone();
        Rc::new(move |event, window, cx| {
            interaction(window, cx);
            activate(event, window, cx);
        })
    }
    /// Registers label activation after registering this enabled focus handle.
    pub fn register_activation(
        &self,
        focus: &FocusHandle,
        activation: Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
    ) {
        for targets in std::iter::once(&self.targets).chain(&self.parent_targets) {
            let mut targets = targets.borrow_mut();
            let target = targets
                .iter_mut()
                .find(|target| target.focus == *focus)
                .unwrap_or_else(|| {
                    panic!("FieldControlBinding: register focus {focus:?} before label activation")
                });
            target.activation = Some(activation.clone());
        }
    }
    pub(crate) fn compose_with(mut self, parent: Self) -> Self {
        self.disabled |= parent.disabled;
        self.required |= parent.required;
        self.invalid |= parent.invalid;
        self.label = self.label.or(parent.label);
        self.description = [parent.description, self.description]
            .into_iter()
            .filter(|text| !text.is_empty())
            .map(|text| text.to_string())
            .collect::<Vec<_>>()
            .join(" ")
            .into();
        for targets in std::iter::once(parent.targets).chain(parent.parent_targets) {
            if !Rc::ptr_eq(&self.targets, &targets)
                && !self
                    .parent_targets
                    .iter()
                    .any(|current| Rc::ptr_eq(current, &targets))
            {
                self.parent_targets.push(targets);
            }
        }
        let local_interaction = self.interaction;
        let parent_interaction = parent.interaction;
        self.interaction = Rc::new(move |window, cx| {
            parent_interaction(window, cx);
            local_interaction(window, cx);
        });
        let local_validation = self.validation;
        let parent_validation = parent.validation;
        self.validation = Rc::new(move |window, cx| {
            parent_validation(window, cx);
            local_validation(window, cx);
        });
        self
    }
    pub(crate) fn for_item(&self) -> Self {
        Self {
            label: None,
            required: false,
            ..self.clone()
        }
    }
}
type Encoder<V> = Rc<dyn Fn(&V) -> crate::FormValue>;
type Validator<V> = Rc<dyn Fn(&V) -> Vec<SharedString>>;
struct Runtime<V> {
    initial: V,
    value: V,
    filled: bool,
    focused: bool,
    hovered: bool,
    touched: bool,
    marked_dirty: bool,
    disabled: bool,
    submitted: bool,
    mode: FieldValidationMode,
    required: Option<SharedString>,
    validator: Option<Validator<V>>,
    validity: FieldValidity,
    action_sequence: u64,
    validation_requested: bool,
    published: Option<FieldState>,
    form_epoch: Option<(gpui::EntityId, u64)>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}
impl<V: Clone + PartialEq> Runtime<V> {
    fn validate(&mut self) {
        if self.disabled {
            return;
        }
        let mut errors = Vec::new();
        if !self.filled && (self.marked_dirty || self.submitted) {
            if let Some(message) = &self.required {
                errors.push(FieldValidationError {
                    kind: FieldErrorKind::ValueMissing,
                    message: message.clone(),
                });
            }
        }
        if let Some(validate) = &self.validator {
            errors.extend(
                validate(&self.value)
                    .into_iter()
                    .filter(|message| !message.is_empty())
                    .map(|message| FieldValidationError {
                        kind: FieldErrorKind::Custom,
                        message,
                    }),
            );
        }
        self.validity = if errors.is_empty() {
            FieldValidity::Valid
        } else {
            FieldValidity::Invalid(errors)
        };
    }
    /// Retires owned errors after an accepted change resolves native required
    /// validity. Custom validation resumes at its configured boundary; external
    /// errors and explicit invalidity are composed separately by `state`.
    fn revalidate_accepted_change(&mut self) {
        if self.disabled || (self.required.is_some() && !self.filled) {
            return;
        }
        if matches!(self.validity, FieldValidity::Invalid(_)) {
            self.validity = FieldValidity::Valid;
        }
    }

    fn reset(&mut self) {
        self.initial = self.value.clone();
        self.touched = false;
        self.marked_dirty = false;
        self.submitted = false;
        self.validity = FieldValidity::Unchecked;
    }
    fn state(&self, external: &[SharedString], invalid: bool, dirty: bool) -> FieldState {
        let mut errors = if self.disabled {
            Vec::new()
        } else {
            match &self.validity {
                FieldValidity::Invalid(errors) => errors.clone(),
                _ => Vec::new(),
            }
        };
        errors.extend(
            external
                .iter()
                .filter(|message| !message.is_empty())
                .map(|message| FieldValidationError {
                    kind: FieldErrorKind::Custom,
                    message: message.clone(),
                }),
        );
        let validity = if invalid || !errors.is_empty() {
            FieldValidity::Invalid(errors)
        } else if self.disabled {
            FieldValidity::Unchecked
        } else {
            self.validity.clone()
        };
        FieldState {
            disabled: self.disabled,
            touched: self.touched,
            dirty,
            filled: self.filled,
            focused: self.focused,
            validity,
        }
    }
}

fn field_text<E: StatefulInteractiveElement>(element: E, text: SharedString) -> E {
    element.role(Role::Label).aria_value(text)
}

/// A caller-styled label. Clicking activates a single checkbox/switch or focuses
/// a group's first Tab stop, according to the control's own label behavior.
pub struct FieldLabel {
    element: Stateful<Div>,
    text: SharedString,
    state_style: Option<Rc<dyn Fn(&FieldState) -> StyleRefinement>>,
}
impl FieldLabel {
    pub fn new(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            element: div().id("field-label").child(text.clone()),
            text,
            state_style: None,
        }
    }
    /// Resolves presentation from the containing field's current native state.
    pub fn state_style(mut self, style: impl Fn(&FieldState) -> StyleRefinement + 'static) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
}
impl Styled for FieldLabel {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
#[derive(IntoElement)]
pub struct FieldDescription {
    element: Stateful<Div>,
    text: SharedString,
}
impl FieldDescription {
    pub fn new(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            element: div().id("field-description").child(text.clone()),
            text,
        }
    }
}
impl Styled for FieldDescription {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl RenderOnce for FieldDescription {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        field_text(self.element, self.text)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldErrorMatch {
    Invalid,
    ValueMissing,
    Custom,
    Always,
}
pub struct FieldError {
    element: Stateful<Div>,
    matcher: FieldErrorMatch,
    message: Option<SharedString>,
    render_messages: Option<ErrorPresentation>,
    role: Role,
}
type ErrorPresentation = Box<dyn FnOnce(&[SharedString], &mut Window, &mut App) -> AnyElement>;
impl FieldError {
    pub fn new(matcher: FieldErrorMatch) -> Self {
        Self {
            element: div().id("field-error"),
            matcher,
            message: None,
            render_messages: None,
            role: Role::Label,
        }
    }
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }
    /// Presents matched messages inside the native error's accessible outer element.
    /// Matching, visibility, and the control's description remain native.
    pub fn render_messages<E: IntoElement>(
        mut self,
        render: impl FnOnce(&[SharedString], &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_messages = Some(Box::new(move |messages, window, cx| {
            render(messages, window, cx).into_any_element()
        }));
        self
    }
    /// Sets the native error node's accessibility role independently of its content.
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
    fn messages(&self, state: &FieldState) -> Vec<SharedString> {
        if state.disabled && self.matcher != FieldErrorMatch::Always {
            return Vec::new();
        }
        let errors = match &state.validity {
            FieldValidity::Invalid(errors) => errors.as_slice(),
            _ => &[],
        };
        let matches = self.matcher == FieldErrorMatch::Always
            || (state.invalid()
                && (self.matcher == FieldErrorMatch::Invalid
                    || errors.iter().any(|error| {
                        matches!(
                            (self.matcher, error.kind),
                            (FieldErrorMatch::ValueMissing, FieldErrorKind::ValueMissing)
                                | (FieldErrorMatch::Custom, FieldErrorKind::Custom)
                        )
                    })));
        if !matches {
            return Vec::new();
        }
        if let Some(message) = &self.message {
            return vec![message.clone()];
        }
        errors
            .iter()
            .filter(|error| match self.matcher {
                FieldErrorMatch::ValueMissing => error.kind == FieldErrorKind::ValueMissing,
                FieldErrorMatch::Custom => error.kind == FieldErrorKind::Custom,
                _ => true,
            })
            .map(|error| error.message.clone())
            .collect()
    }
}
impl Styled for FieldError {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

type LabelClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type FieldLayout = Box<dyn FnOnce(FieldParts, &FieldState, &mut Window, &mut App) -> AnyElement>;

/// Native field parts with naming, control binding, and label activation already registered.
/// A layout consumes these elements; it does not rediscover or register controls.
pub struct FieldParts {
    pub label: Option<AnyElement>,
    pub control: AnyElement,
    pub description: Option<AnyElement>,
    pub errors: Vec<AnyElement>,
    pub presentation: FieldPresentationState,
    label_click: LabelClick,
}
/// Pointer and keyboard-focus facts for source-owned field presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldPresentationState {
    pub hovered: bool,
    pub focus_visible: bool,
}
impl FieldParts {
    /// Extends the native label's activation target to a surrounding choice card.
    /// Nested controls keep their own input handling and stop propagation normally.
    pub fn label_container(&self, content: impl IntoElement) -> Stateful<Div> {
        let activate = self.label_click.clone();
        div()
            .id("field-label-container")
            .on_click(move |event, window, cx| activate(event, window, cx))
            .child(content)
    }
}

/// Labeling, focus and synchronous validation shared across form controls.
/// The field owns interaction/validation state; the application owns the value.
/// Styling stays on the label, control, description, and error parts.
#[derive(IntoElement)]
pub struct Field<C: FieldControl> {
    id: ElementId,
    element: Stateful<Div>,
    control: C,
    label: Option<FieldLabel>,
    description: Option<FieldDescription>,
    errors: Vec<FieldError>,
    disabled: bool,
    invalid: bool,
    external_errors: Vec<SharedString>,
    mode: Option<FieldValidationMode>,
    name: Option<SharedString>,
    encoder: Option<Encoder<C::Value>>,
    required: Option<SharedString>,
    validator: Option<Validator<C::Value>>,
    actions: Option<FieldActions>,
    change: Option<Rc<dyn Fn(&FieldState, &mut Window, &mut App)>>,
    state_style: Option<Rc<dyn Fn(&FieldState) -> StyleRefinement>>,
    layout: Option<FieldLayout>,
    present_control: Option<Box<dyn FnOnce(C, &FieldState, FieldPresentationState) -> C>>,
}
impl<C: FieldControl> Field<C> {
    pub fn new(id: impl Into<ElementId>, control: C) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            control,
            label: None,
            description: None,
            errors: Vec::new(),
            disabled: false,
            invalid: false,
            external_errors: Vec::new(),
            mode: None,
            name: None,
            encoder: None,
            required: None,
            validator: None,
            actions: None,
            change: None,
            state_style: None,
            layout: None,
            present_control: None,
        }
    }
    /// Arranges already bound parts without changing validation, names, or input ownership.
    pub fn layout<E: IntoElement>(
        mut self,
        layout: impl FnOnce(FieldParts, &FieldState, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.layout = Some(Box::new(move |parts, state, window, cx| {
            layout(parts, state, window, cx).into_any_element()
        }));
        self
    }
    /// Applies presentation to the typed control from native field facts.
    pub fn present_control(
        mut self,
        present: impl FnOnce(C, &FieldState, FieldPresentationState) -> C + 'static,
    ) -> Self {
        self.present_control = Some(Box::new(present));
        self
    }
    /// Registers a named value with the containing Form using its typed conversion.
    pub fn name(self, name: impl Into<SharedString>) -> Self
    where
        C::Value: crate::FormFieldValue,
    {
        self.name_with(name, crate::FormFieldValue::to_form_value)
    }
    /// Names a field whose application value requires an explicit submission conversion.
    pub fn name_with(
        mut self,
        name: impl Into<SharedString>,
        encode: impl Fn(&C::Value) -> crate::FormValue + 'static,
    ) -> Self {
        let name = name.into();
        assert!(
            !name.is_empty(),
            "Field {}: a nonempty form name is required",
            self.id
        );
        self.name = Some(name);
        self.encoder = Some(Rc::new(encode));
        self
    }
    pub fn label(mut self, label: FieldLabel) -> Self {
        self.label = Some(label);
        self
    }
    /// Resolves presentation without transferring validation or input ownership.
    pub fn state_style(mut self, style: impl Fn(&FieldState) -> StyleRefinement + 'static) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
    pub fn description(mut self, description: FieldDescription) -> Self {
        self.description = Some(description);
        self
    }
    pub fn error(mut self, error: FieldError) -> Self {
        self.errors.push(error);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    pub fn external_errors(mut self, errors: Vec<SharedString>) -> Self {
        self.external_errors = errors;
        self
    }
    pub fn validation_mode(mut self, mode: FieldValidationMode) -> Self {
        self.mode = Some(mode);
        self
    }
    pub fn required(mut self, message: impl Into<SharedString>) -> Self {
        self.required = Some(message.into());
        self
    }
    pub fn validate(mut self, validate: impl Fn(&C::Value) -> Vec<SharedString> + 'static) -> Self {
        self.validator = Some(Rc::new(validate));
        self
    }
    pub fn actions(mut self, actions: &FieldActions) -> Self {
        self.actions = Some(actions.clone());
        self
    }
    pub fn on_state_change(
        mut self,
        change: impl Fn(&FieldState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl<C: FieldControl> Styled for Field<C> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
/// A group control registered directly or through a labeled Field.
/// The containing group prepares selection, focus and input before rendering.
#[derive(IntoElement)]
pub enum FieldControlItem<C: FieldControl> {
    Control(C),
    Field(Field<C>),
}
impl<C: FieldControl> From<C> for FieldControlItem<C> {
    fn from(control: C) -> Self {
        Self::Control(control)
    }
}
impl<C: FieldControl> From<Field<C>> for FieldControlItem<C> {
    fn from(field: Field<C>) -> Self {
        Self::Field(field)
    }
}
impl<C: FieldControl> FieldControlItem<C> {
    pub(crate) fn control(&self) -> &C {
        match self {
            Self::Control(control) => control,
            Self::Field(field) => &field.control,
        }
    }
    pub(crate) fn disabled(&self) -> bool {
        match self {
            Self::Control(control) => control.field_disabled(),
            Self::Field(field) => field.disabled || field.control.field_disabled(),
        }
    }
    pub(crate) fn map_control(self, map: impl FnOnce(C) -> C) -> Self {
        match self {
            Self::Control(control) => Self::Control(map(control)),
            Self::Field(mut field) => {
                field.control = map(field.control);
                Self::Field(field)
            }
        }
    }
}
impl<C: FieldControl> RenderOnce for FieldControlItem<C> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        match self {
            Self::Control(control) => control.into_any_element(),
            Self::Field(field) => field.into_any_element(),
        }
    }
}

impl<C: FieldControl> RenderOnce for Field<C> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= crate::fieldset::controls_disabled(window);
        let form = window
            .element_context::<crate::form::FormContext>()
            .cloned();
        let mode = self
            .mode
            .or_else(|| form.as_ref().map(|form| form.mode))
            .unwrap_or(FieldValidationMode::OnSubmit);
        let value = self.control.field_value();
        let filled = self.control.field_filled();
        let requires_value = self.control.field_requires_value();
        let disabled = self.disabled || self.control.field_disabled();
        let behavior = self.control.field_label_behavior();
        let runtime =
            window.use_keyed_state((self.id.clone(), "field-runtime"), cx, |window, cx| {
                let focus = cx.focus_handle().tab_stop(false);
                let enter = cx.on_focus_in(
                    &focus,
                    window,
                    |runtime: &mut Runtime<C::Value>, window, cx| {
                        runtime.focused = true;
                        window.refresh();
                        cx.notify();
                    },
                );
                let exit = cx.on_focus_out(
                    &focus,
                    window,
                    |runtime: &mut Runtime<C::Value>, _, window, cx| {
                        runtime.focused = false;
                        if !runtime.disabled {
                            runtime.touched = true;
                            if runtime.mode == FieldValidationMode::OnBlur {
                                runtime.validate();
                            }
                        }
                        window.refresh();
                        cx.notify();
                    },
                );
                Runtime {
                    initial: value.clone(),
                    value: value.clone(),
                    filled,
                    focused: false,
                    hovered: false,
                    touched: false,
                    marked_dirty: false,
                    disabled,
                    submitted: false,
                    mode,
                    required: self.required.clone(),
                    validator: self.validator.clone(),
                    validity: FieldValidity::Unchecked,
                    action_sequence: 0,
                    validation_requested: false,
                    published: None,
                    form_epoch: None,
                    focus,
                    _subscriptions: vec![enter, exit],
                }
            });
        if let (Some(form), Some(name)) = (&form, &self.name) {
            if runtime.read(cx).value != value {
                form.clear_errors(name, window, cx);
            }
            self.external_errors.extend(form.errors(name, cx));
        }
        let (state, publish) = runtime.update(cx, |runtime, _| {
            let changed = runtime.value != value;
            runtime.value = value;
            runtime.filled = filled;
            let reenabled = runtime.disabled && !disabled;
            runtime.disabled = disabled;
            runtime.mode = mode;
            runtime.required = self.required.clone().filter(|_| requires_value);
            runtime.validator = self.validator;
            runtime.marked_dirty |= runtime.value != runtime.initial;
            if let Some(form) = &form {
                runtime.submitted |= form.submit_count > 0;
            }
            let validates_changes = mode == FieldValidationMode::OnChange
                || (mode == FieldValidationMode::OnSubmit && runtime.submitted);
            let was_checked = !matches!(runtime.validity, FieldValidity::Unchecked);
            let mut validate =
                (changed && validates_changes) || (reenabled && (validates_changes || was_checked));
            if let Some(actions) = &self.actions {
                let (sequence, command) = actions.request.get();
                if sequence != runtime.action_sequence {
                    runtime.action_sequence = sequence;
                    match command {
                        Command::Validate => {
                            runtime.submitted = true;
                            validate = true;
                        }
                        Command::Reset => {
                            runtime.reset();
                            validate = false;
                        }
                    }
                }
            }
            if runtime.validation_requested {
                runtime.validation_requested = false;
                runtime.submitted = true;
                validate = true;
            }
            if let Some(form) = &form {
                runtime.submitted |= form.submit_count > 0;
                let token = (form.identity(), form.epoch);
                if runtime.form_epoch != Some(token) {
                    runtime.form_epoch = Some(token);
                    let targeted = form.requests.iter().any(|request| match request {
                        crate::form::Request::Submit(_) | crate::form::Request::ValidateAll => true,
                        crate::form::Request::ValidateField(name) => {
                            self.name.as_ref() == Some(name)
                        }
                        crate::form::Request::FocusErrors => false,
                    });
                    if targeted {
                        runtime.submitted = true;
                        validate = true;
                    }
                }
            }
            if validate {
                runtime.validate();
            } else if changed {
                runtime.revalidate_accepted_change();
            }
            let dirty = self
                .control
                .field_is_dirty(&runtime.value, &runtime.initial);
            let state = runtime.state(&self.external_errors, self.invalid, dirty);
            let publish = runtime.published.as_ref() != Some(&state);
            runtime.published = Some(state.clone());
            (state, publish)
        });
        if publish {
            if let Some(change) = self.change {
                let state = state.clone();
                window.defer(cx, move |window, cx| change(&state, window, cx));
            }
        }
        let label_id: SharedString = format!("kinu-field-{:?}-label", runtime.entity_id()).into();
        let error_messages = self
            .errors
            .iter()
            .map(|error| error.messages(&state))
            .collect::<Vec<_>>();
        let description = self
            .description
            .as_ref()
            .map(|description| description.text.to_string())
            .into_iter()
            .chain(error_messages.iter().flatten().map(ToString::to_string))
            .collect::<Vec<_>>()
            .join(" ");
        let targets = Rc::new(RefCell::new(Vec::<FocusTarget>::new()));
        let interaction: InteractionHandler = {
            let runtime = runtime.clone();
            Rc::new(move |window, cx| {
                runtime.update(cx, |runtime, cx| {
                    runtime.touched = true;
                    cx.notify();
                });
                window.refresh();
            })
        };
        let validation: InteractionHandler = {
            let runtime = runtime.clone();
            Rc::new(move |window, cx| {
                runtime.update(cx, |runtime, cx| {
                    runtime.touched = true;
                    runtime.validation_requested = true;
                    cx.notify();
                });
                window.refresh();
            })
        };
        let binding = FieldControlBinding {
            disabled,
            required: self.required.is_some(),
            invalid: state.invalid(),
            label: self.label.as_ref().map(|_| label_id.clone()),
            description: description.into(),
            targets: targets.clone(),
            parent_targets: Vec::new(),
            interaction,
            validation,
            submit: form
                .as_ref()
                .map(|form| form.submit_action(crate::FormSubmitReason::Enter)),
        };
        if let Some(form) = &form {
            let weak_targets = Rc::downgrade(&targets);
            let weak_runtime = runtime.downgrade();
            let entry = self
                .name
                .as_ref()
                .filter(|_| !disabled)
                .map(|name| crate::FormEntry {
                    name: name.clone(),
                    value: (self
                        .encoder
                        .as_ref()
                        .expect("named fields have a submission conversion"))(
                        &runtime.read(cx).value,
                    ),
                });
            form.register(
                crate::form::Registration {
                    id: runtime.entity_id(),
                    name: self.name.clone(),
                    entry,
                    state: state.clone(),
                    targets: Rc::new(move || {
                        weak_targets.upgrade().map_or_else(Vec::new, |targets| {
                            targets
                                .borrow()
                                .iter()
                                .map(|t| crate::form::Target {
                                    focus: t.focus.clone(),
                                    select: t.select.clone(),
                                })
                                .collect()
                        })
                    }),
                    alive: Rc::new(move || weak_runtime.upgrade().is_some()),
                },
                cx,
            );
        }
        if let Some(style) = &self.state_style {
            self.element.style().refine(&style(&state));
        }
        let label_click: LabelClick = Rc::new(move |event, window, cx| {
            if disabled {
                return;
            }
            let target = {
                let targets = targets.borrow();
                targets
                    .iter()
                    .find(|target| target.focus.tab_stop)
                    .or_else(|| targets.first())
                    .map(|target| (target.focus.clone(), target.activation.clone()))
            };
            if let Some((focus, activate)) = target {
                focus.focus(window, cx);
                if behavior == FieldLabelBehavior::Activate {
                    if let Some(activate) = activate {
                        activate(event, window, cx);
                    }
                }
            }
            cx.stop_propagation();
        });
        let label = self.label.map(|mut label| {
            if let Some(style) = &label.state_style {
                label.element.style().refine(&style(&state));
            }
            let activate = label_click.clone();
            field_text(label.element.accessibility_id(label_id), label.text)
                .on_click(move |event, window, cx| activate(event, window, cx))
                .into_any_element()
        });
        let presentation = FieldPresentationState {
            hovered: runtime.read(cx).hovered,
            focus_visible: state.focused && window.last_input_was_keyboard(),
        };
        let control = match self.present_control {
            Some(present) => present(self.control, &state, presentation),
            None => self.control,
        }
        .with_field(binding)
        .into_any_element();
        let mut errors = Vec::new();
        for (index, (mut error, messages)) in
            self.errors.into_iter().zip(error_messages).enumerate()
        {
            if !messages.is_empty() {
                let text: SharedString = messages
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into();
                let content = match error.render_messages.take() {
                    Some(render) => render(&messages, window, cx),
                    None => text.clone().into_any_element(),
                };
                errors.push(
                    field_text(
                        error.element.id(("field-error", index)).child(content),
                        text,
                    )
                    .role(error.role)
                    .into_any_element(),
                );
            }
        }
        let description = self.description.map(|description| {
            field_text(description.element, description.text).into_any_element()
        });
        let parts = FieldParts {
            label,
            control,
            description,
            errors,
            presentation,
            label_click,
        };
        let children = match self.layout {
            Some(layout) => vec![layout(parts, &state, window, cx)],
            None => parts
                .label
                .into_iter()
                .chain(std::iter::once(parts.control))
                .chain(parts.errors)
                .chain(parts.description)
                .collect(),
        };
        let hover_runtime = runtime.clone();
        self.element
            .track_focus(&runtime.read(cx).focus)
            .on_hover(move |hovered, _, cx| {
                hover_runtime.update(cx, |runtime, cx| {
                    if runtime.hovered != *hovered {
                        runtime.hovered = *hovered;
                        cx.notify();
                    }
                });
            })
            .children(children)
    }
}

impl FieldControl for super::Checkbox {
    type Value = super::CheckState;
    fn field_value(&self) -> Self::Value {
        self.state
    }
    fn field_filled(&self) -> bool {
        self.state == super::CheckState::Checked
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
impl FieldControl for super::Switch {
    type Value = bool;
    fn field_value(&self) -> Self::Value {
        self.checked
    }
    fn field_filled(&self) -> bool {
        self.checked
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
impl<T: Clone + Eq + 'static> FieldControl for super::RadioGroup<T> {
    type Value = Option<T>;
    fn field_value(&self) -> Self::Value {
        self.selected.clone()
    }
    fn field_filled(&self) -> bool {
        self.selected.is_some()
    }
    fn field_disabled(&self) -> bool {
        self.disabled
    }
    fn field_label_behavior(&self) -> FieldLabelBehavior {
        FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.element = binding.decorate(self.element);
        self.field = Some(binding);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Button, CheckState, Checkbox, CheckboxGroup, CheckboxGroupItem, RadioGroup, RadioItem,
        Slider, SliderScale, SliderThumb, SliderTrack, SliderValue, Switch,
        test_support::{click, draw as draw_frame, key},
    };
    use gpui::{AnyElement, Context, Element as _, Render, TestAppContext, px};
    fn draw(cx: &mut gpui::VisualTestContext) {
        cx.update(|window, _| window.activate_window());
        draw_frame(cx);
        cx.run_until_parked();
    }
    struct SlottedFixture {
        checked: CheckState,
        changes: usize,
        disabled: bool,
        focus: FocusHandle,
        rendered_messages: Rc<RefCell<Vec<SharedString>>>,
    }
    impl Render for SlottedFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let messages = self.rendered_messages.clone();
            Field::new(
                "slotted",
                Checkbox::new("slotted-control", self.checked)
                    .track_focus(&self.focus)
                    .size(px(16.))
                    .on_change(cx.listener(|this, value: &CheckState, _, cx| {
                        this.checked = *value;
                        this.changes += 1;
                        cx.notify();
                    })),
            )
            .disabled(self.disabled)
            .label(FieldLabel::new("Accept updates"))
            .description(FieldDescription::new("Workspace updates"))
            .error(
                FieldError::new(FieldErrorMatch::Always)
                    .message("Review this choice")
                    .render_messages(move |matched, _, _| {
                        *messages.borrow_mut() = matched.to_vec();
                        div().children(matched.iter().cloned())
                    }),
            )
            .layout(|parts, _, _, _| {
                let card = parts
                    .label_container(div())
                    .debug_selector(|| "slotted-card".into())
                    .flex()
                    .flex_col()
                    .w(px(320.))
                    .p(px(20.))
                    .gap(px(4.));
                card.children(parts.label)
                    .child(parts.control)
                    .children(parts.description)
                    .children(parts.errors)
            })
        }
    }
    #[gpui::test]
    fn slotted_label_container_activates_once_and_keeps_native_disabled_and_focus(
        cx: &mut TestAppContext,
    ) {
        let messages = Rc::new(RefCell::new(Vec::new()));
        let copied = messages.clone();
        let (view, cx) = cx.add_window_view(|_, cx| SlottedFixture {
            checked: CheckState::Unchecked,
            changes: 0,
            disabled: false,
            focus: cx.focus_handle(),
            rendered_messages: copied,
        });
        draw(cx);
        assert_eq!(
            &*messages.borrow(),
            &[SharedString::from("Review this choice")]
        );
        click(cx, "slotted-card");
        draw(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert_eq!(view.checked, CheckState::Checked);
            assert_eq!(view.changes, 1);
            assert!(view.focus.is_focused(window));
        });
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        click(cx, "slotted-card");
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.changes), 1);
    }
    struct StateStyleFixture {
        disabled: bool,
        invalid: bool,
        root: Rc<RefCell<Option<FieldState>>>,
        label: Rc<RefCell<Option<FieldState>>>,
    }
    impl Render for StateStyleFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let root = self.root.clone();
            let label = self.label.clone();
            Field::new("styled-field", crate::Input::new("styled-input", ""))
                .disabled(self.disabled)
                .invalid(self.invalid)
                .state_style(move |state| {
                    *root.borrow_mut() = Some(state.clone());
                    StyleRefinement::default()
                })
                .label(FieldLabel::new("Username").state_style(move |state| {
                    *label.borrow_mut() = Some(state.clone());
                    StyleRefinement::default()
                }))
        }
    }
    #[gpui::test]
    fn presentation_callbacks_receive_current_native_disabled_and_invalid_state(
        cx: &mut TestAppContext,
    ) {
        let root = Rc::new(RefCell::new(None));
        let label = Rc::new(RefCell::new(None));
        let (view, cx) = cx.add_window_view(|_, _| StateStyleFixture {
            disabled: false,
            invalid: false,
            root: root.clone(),
            label: label.clone(),
        });
        draw(cx);
        assert!(!root.borrow().as_ref().unwrap().disabled);
        assert!(!label.borrow().as_ref().unwrap().invalid());
        view.update(cx, |view, cx| {
            view.disabled = true;
            view.invalid = true;
            cx.notify();
        });
        draw(cx);
        let state = root.borrow();
        assert!(state.as_ref().unwrap().disabled);
        assert!(state.as_ref().unwrap().invalid());
        assert_eq!(*state, *label.borrow());
    }
    struct Harness {
        kind: u8,
        checked: bool,
        values: Vec<u8>,
        radio: Option<u8>,
        slider: SliderValue,
        mode: FieldValidationMode,
        disabled: bool,
        external: bool,
        reject: bool,
        actions: FieldActions,
        state: Option<FieldState>,
    }
    impl Harness {
        fn field<C: FieldControl>(&self, control: C, cx: &mut Context<Self>) -> AnyElement {
            let mut label = FieldLabel::new("Preference");
            label.element = label
                .element
                .debug_selector(|| "field-label".into())
                .h(px(24.));
            let mut description = FieldDescription::new("Choose a preference.");
            description.element = description
                .element
                .debug_selector(|| "field-description".into());
            let mut error = FieldError::new(FieldErrorMatch::Invalid);
            error.element = error.element.debug_selector(|| "field-error".into());
            Field::new("preference", control)
                .label(label)
                .description(description)
                .error(error)
                .validation_mode(self.mode)
                .required("A preference is required.")
                .disabled(self.disabled)
                .actions(&self.actions)
                .external_errors(if self.external {
                    vec!["Server rejected this value.".into()]
                } else {
                    vec![]
                })
                .flex()
                .flex_col()
                .w(px(220.))
                .on_state_change(cx.listener(|view, state: &FieldState, _, cx| {
                    view.state = Some(state.clone());
                    cx.notify();
                }))
                .into_any_element()
        }
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let control = match self.kind {
                0 => {
                    let mut checkbox = Checkbox::new(
                        "checkbox",
                        if self.checked {
                            CheckState::Checked
                        } else {
                            CheckState::Unchecked
                        },
                    )
                    .size(px(24.))
                    .on_change(cx.listener(
                        |view, value: &CheckState, _, cx| {
                            if !view.reject {
                                view.checked = *value == CheckState::Checked;
                            }
                            cx.notify();
                        },
                    ));
                    checkbox.control.element =
                        checkbox.control.element.debug_selector(|| "control".into());
                    self.field(checkbox, cx)
                }
                1 => {
                    let mut switch =
                        Switch::new("switch", self.checked)
                            .size(px(24.))
                            .on_change(cx.listener(|view, value: &bool, _, cx| {
                                if !view.reject {
                                    view.checked = *value;
                                }
                                cx.notify();
                            }));
                    switch.control.element =
                        switch.control.element.debug_selector(|| "control".into());
                    self.field(switch, cx)
                }
                2 => self.field(
                    RadioGroup::new("radio", self.radio)
                        .flex()
                        .flex_col()
                        .item(RadioItem::new("a", 0u8).size(px(24.)))
                        .item(RadioItem::new("b", 1u8).size(px(24.)))
                        .on_change(cx.listener(|view, value: &u8, _, cx| {
                            if !view.reject {
                                view.radio = Some(*value);
                            }
                            cx.notify();
                        })),
                    cx,
                ),
                3 => self.field(
                    CheckboxGroup::new("checks", self.values.clone())
                        .flex()
                        .flex_col()
                        .item(CheckboxGroupItem::new("a", 0u8).size(px(24.)))
                        .item(CheckboxGroupItem::new("b", 1u8).size(px(24.)))
                        .on_change(cx.listener(|view, values: &Vec<u8>, _, cx| {
                            if !view.reject {
                                view.values = values.clone();
                            }
                            cx.notify();
                        })),
                    cx,
                ),
                _ => self.field(
                    Slider::new(
                        "slider",
                        self.slider.clone(),
                        SliderScale::new(0., 100., 1., 10.),
                        SliderTrack::new(div()).w(px(200.)).h(px(4.)),
                    )
                    .w(px(200.))
                    .h(px(24.))
                    .thumb(SliderThumb::new("low", "Minimum").size(px(16.)))
                    .thumb(SliderThumb::new("high", "Maximum").size(px(16.)))
                    .on_change(cx.listener(
                        |view, change: &crate::SliderChange, _, cx| {
                            if !view.reject {
                                view.slider = change.value.clone();
                            }
                            cx.notify();
                        },
                    )),
                    cx,
                ),
            };
            div()
                .id("root")
                .tab_group()
                .flex()
                .flex_col()
                .child(control)
                .child(Button::new("after").size(px(30.)).child("After"))
        }
    }
    fn harness(kind: u8) -> Harness {
        Harness {
            kind,
            checked: false,
            values: Vec::new(),
            radio: None,
            slider: SliderValue::Range(vec![25., 75.]),
            mode: FieldValidationMode::OnBlur,
            disabled: false,
            external: false,
            reject: false,
            actions: FieldActions::new(),
            state: None,
        }
    }
    #[gpui::test]
    fn label_activates_single_controls_and_focuses_groups(cx: &mut TestAppContext) {
        for kind in 0..5 {
            let (view, cx) = cx.add_window_view(move |_, _| harness(kind));
            draw(cx);
            click(cx, "field-label");
            if kind < 2 {
                cx.update(|_, cx| assert!(view.read(cx).checked));
            } else {
                cx.update(|_, cx| {
                    assert_eq!(view.read(cx).radio, None);
                    assert!(view.read(cx).values.is_empty());
                });
                key(cx, if kind == 4 { "right" } else { "space" });
                cx.update(|_, cx| match kind {
                    2 => assert_eq!(view.read(cx).radio, Some(0)),
                    3 => assert_eq!(view.read(cx).values, vec![0]),
                    _ => assert_eq!(view.read(cx).slider, SliderValue::Range(vec![26., 75.])),
                });
            }
            draw(cx);
            cx.run_until_parked();
            cx.update(|_, cx| {
                let state = view.read(cx).state.as_ref().unwrap();
                assert!(
                    state.focused && state.touched && state.dirty && state.filled,
                    "kind={kind}, {state:?}"
                );
            });
        }
    }
    #[gpui::test]
    fn blur_validation_excludes_internal_focus_transfers(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness(0));
        draw(cx);
        click(cx, "field-label");
        key(cx, "space");
        draw(cx);
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).state.as_ref().unwrap().validity,
                FieldValidity::Unchecked
            )
        });
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        cx.run_until_parked();
        assert!(cx.debug_bounds("field-error").is_some());
        cx.update(|_, cx| {
            let state = view.read(cx).state.as_ref().unwrap();
            assert!(!state.focused && state.touched && !state.dirty && state.invalid());
        });
        let (view, cx) = cx.add_window_view(|_, _| harness(4));
        draw(cx);
        click(cx, "field-label");
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        cx.run_until_parked();
        cx.update(|_, cx| {
            let state = view.read(cx).state.as_ref().unwrap();
            assert!(state.focused);
            assert_eq!(state.validity, FieldValidity::Unchecked);
        });
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).state.as_ref().unwrap().validity,
                FieldValidity::Valid
            )
        });
    }
    #[gpui::test]
    fn submit_revalidates_changes_reset_and_rejection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut h = harness(0);
            h.mode = FieldValidationMode::OnSubmit;
            h
        });
        draw(cx);
        cx.update(|window, cx| view.read(cx).actions.validate(window));
        draw(cx);
        cx.run_until_parked();
        assert!(cx.debug_bounds("field-error").is_some());
        click(cx, "field-label");
        draw(cx);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).state.as_ref().unwrap().validity,
                FieldValidity::Valid
            )
        });
        assert!(cx.debug_bounds("field-error").is_none());
        view.update(cx, |view, cx| {
            view.reject = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "space");
        draw(cx);
        cx.update(|_, cx| {
            assert!(view.read(cx).checked);
            assert_eq!(
                view.read(cx).state.as_ref().unwrap().validity,
                FieldValidity::Valid
            );
        });
        cx.update(|window, cx| view.read(cx).actions.reset(window));
        draw(cx);
        cx.run_until_parked();
        cx.update(|_, cx| {
            let state = view.read(cx).state.as_ref().unwrap();
            assert!(!state.touched && !state.dirty);
            assert_eq!(state.validity, FieldValidity::Unchecked);
        });
    }
    #[gpui::test]
    fn disabled_controls_and_labels_preserve_values_and_external_invalidity(
        cx: &mut TestAppContext,
    ) {
        for kind in 0..5 {
            let (view, cx) = cx.add_window_view(move |_, _| {
                let mut h = harness(kind);
                h.disabled = true;
                h.external = true;
                h
            });
            draw(cx);
            click(cx, "field-label");
            key(cx, "space");
            key(cx, "right");
            draw(cx);
            cx.run_until_parked();
            cx.update(|_, cx| {
                let view = view.read(cx);
                assert!(!view.checked && view.radio.is_none() && view.values.is_empty());
                let state = view.state.as_ref().unwrap();
                assert!(state.disabled && state.invalid());
                assert!(!state.dirty && !state.touched);
            });
            assert!(cx.debug_bounds("field-error").is_none());
        }
    }
    #[gpui::test]
    fn binding_reports_required_invalid_disabled_description_without_replacing_role(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = cx.add_window_view(|_, _| harness(0));
        cx.update(|window, cx| {
            let binding = FieldControlBinding {
                disabled: true,
                required: true,
                invalid: true,
                label: None,
                description: "Choose a preference. Required.".into(),
                targets: Rc::new(RefCell::new(Vec::new())),
                parent_targets: Vec::new(),
                interaction: Rc::new(|_, _| {}),
                validation: Rc::new(|_, _| {}),
                submit: None,
            };
            let mut control = Checkbox::new("probe", CheckState::Checked);
            control.control.focus = Some(cx.focus_handle());
            let checkbox = control
                .with_field(binding)
                .render(window, cx)
                .into_element();
            let mut node = gpui::accesskit::Node::new(Role::CheckBox);
            checkbox.write_a11y_info(&mut node);
            assert!(node.is_required() && node.is_disabled());
            assert_eq!(node.invalid(), Some(gpui::accesskit::Invalid::True));
            assert_eq!(node.description(), Some("Choose a preference. Required."));
            assert_eq!(checkbox.a11y_role(), Some(Role::CheckBox));
        });
    }
    #[gpui::test]
    fn label_activation_does_not_retain_its_own_focus_registry(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| harness(0));
        cx.update(|window, cx| {
            let targets = Rc::new(RefCell::new(Vec::new()));
            let weak = Rc::downgrade(&targets);
            let binding = FieldControlBinding {
                disabled: false,
                required: false,
                invalid: false,
                label: None,
                description: "".into(),
                targets: targets.clone(),
                parent_targets: Vec::new(),
                interaction: Rc::new(|_, _| {}),
                validation: Rc::new(|_, _| {}),
                submit: None,
            };
            let mut checkbox = Checkbox::new("probe", CheckState::Unchecked)
                .with_field(binding.clone())
                .on_change(|_, _, _| {});
            checkbox.control.focus = Some(cx.focus_handle());
            let element = checkbox.render(window, cx).into_element();
            drop(element);
            drop(binding);
            drop(targets);
            assert!(
                weak.upgrade().is_none(),
                "field activation retained its focus registry"
            );
        });
    }
    #[test]
    fn accessible_field_text_is_the_value_of_a_label_node() {
        let element = field_text(div().id("label"), "Product updates".into());
        let mut node = gpui::accesskit::Node::new(Role::Label);
        element.write_a11y_info(&mut node);
        assert_eq!(node.value(), Some("Product updates"));
    }
    #[test]
    fn error_matching_preserves_external_messages_and_hides_disabled_computed_errors() {
        let state = FieldState {
            disabled: false,
            touched: true,
            dirty: true,
            filled: false,
            focused: false,
            validity: FieldValidity::Invalid(vec![
                FieldValidationError {
                    kind: FieldErrorKind::ValueMissing,
                    message: "Required".into(),
                },
                FieldValidationError {
                    kind: FieldErrorKind::Custom,
                    message: "Unavailable".into(),
                },
            ]),
        };
        assert_eq!(
            FieldError::new(FieldErrorMatch::Custom).messages(&state),
            vec![SharedString::from("Unavailable")]
        );
        assert_eq!(
            FieldError::new(FieldErrorMatch::ValueMissing).messages(&state),
            vec![SharedString::from("Required")]
        );
        let disabled = FieldState {
            disabled: true,
            ..state
        };
        assert!(
            FieldError::new(FieldErrorMatch::Invalid)
                .messages(&disabled)
                .is_empty()
        );
        assert_eq!(
            FieldError::new(FieldErrorMatch::Always)
                .message("External")
                .messages(&disabled),
            vec![SharedString::from("External")]
        );
    }
    fn choice_label(text: &'static str, selector: &'static str) -> FieldLabel {
        let mut label = FieldLabel::new(text);
        label.element = label.element.debug_selector(move || selector.into());
        label
    }
    struct ComposedRadio {
        selected: Option<u8>,
        disabled: bool,
        item_disabled: bool,
        read_only: bool,
        reject: bool,
        outer: Option<FieldState>,
        inner: Option<FieldState>,
    }
    impl Render for ComposedRadio {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let option = |id, value| {
                RadioItem::new(id, value)
                    .size(px(16.))
                    .border_1()
                    .focus_visible(|style| {
                        style
                            .outline_width(px(2.))
                            .outline_offset(px(2.))
                            .outline_color(gpui::black())
                    })
            };
            Field::new(
                "composed-radio-outer",
                RadioGroup::new("composed-radio", self.selected)
                    .read_only(self.read_only)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .item(
                        Field::new("composed-radio-first", option("radio-first", 0))
                            .label(choice_label("First", "composed-radio-first-label"))
                            .required("Choose first")
                            .validation_mode(FieldValidationMode::OnChange)
                            .on_state_change(cx.listener(|this, state: &FieldState, _, _| {
                                this.inner = Some(state.clone())
                            }))
                            .flex()
                            .flex_row_reverse()
                            .items_center()
                            .gap(px(8.)),
                    )
                    .item(
                        Field::new("composed-radio-last", option("radio-last", 1))
                            .disabled(self.item_disabled)
                            .label(choice_label("Last", "composed-radio-last-label"))
                            .flex()
                            .flex_row_reverse()
                            .items_center()
                            .gap(px(8.)),
                    )
                    .on_change(cx.listener(|this, value: &u8, _, cx| {
                        if !this.reject {
                            this.selected = Some(*value);
                        }
                        cx.notify();
                    })),
            )
            .disabled(self.disabled)
            .label(choice_label("Choice", "composed-radio-outer-label"))
            .required("Choose one")
            .validation_mode(FieldValidationMode::OnChange)
            .on_state_change(
                cx.listener(|this, state: &FieldState, _, _| this.outer = Some(state.clone())),
            )
            .flex()
            .flex_col()
        }
    }
    #[gpui::test]
    fn composed_radio_fields_share_labels_focus_validation_and_arrow_changes(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| ComposedRadio {
            selected: None,
            disabled: false,
            item_disabled: false,
            read_only: false,
            reject: false,
            outer: None,
            inner: None,
        });
        draw(cx);
        click(cx, "composed-radio-first-label");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.selected, Some(0));
            for state in [view.outer.as_ref().unwrap(), view.inner.as_ref().unwrap()] {
                assert!(state.touched && state.dirty);
                assert_eq!(state.validity, FieldValidity::Valid);
            }
        });
        key(cx, "right");
        draw(cx);
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(1)));
        key(cx, "enter");
        draw(cx);
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(1)));
        key(cx, "space");
        draw(cx);
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(1)));
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.reject = true;
                cx.notify();
            })
        });
        click(cx, "composed-radio-first-label");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(1)));
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.reject = false;
                view.read_only = true;
                cx.notify();
            })
        });
        draw(cx);
        click(cx, "composed-radio-first-label");
        key(cx, "right");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(1)));
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.disabled = true;
                view.read_only = false;
                cx.notify();
            })
        });
        draw(cx);
        click(cx, "composed-radio-last-label");
        key(cx, "left");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(1)));
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.disabled = false;
                view.selected = Some(0);
                view.item_disabled = true;
                cx.notify();
            })
        });
        draw(cx);
        click(cx, "composed-radio-first-label");
        key(cx, "right");
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).selected,
                Some(0),
                "Disabled Field must be skipped by group navigation"
            )
        });
        click(cx, "composed-radio-last-label");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(0)));
    }
    struct ComposedCheckboxes {
        values: Vec<u8>,
        disabled: bool,
        item_disabled: bool,
        read_only: bool,
        reject: bool,
        outer: Option<FieldState>,
        inner: Option<FieldState>,
    }
    impl Render for ComposedCheckboxes {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Field::new(
                "composed-checks-outer",
                CheckboxGroup::new("composed-checks", self.values.clone())
                    .read_only(self.read_only)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .parent(
                        Field::new(
                            "composed-checks-parent",
                            crate::CheckboxGroupParent::new("checks-parent").size(px(16.)),
                        )
                        .label(choice_label("All", "composed-checks-parent-label"))
                        .flex()
                        .flex_row_reverse()
                        .items_center()
                        .gap(px(8.)),
                    )
                    .item(
                        Field::new(
                            "composed-checks-first",
                            CheckboxGroupItem::new("checks-first", 0).size(px(16.)),
                        )
                        .label(choice_label("First", "composed-checks-first-label"))
                        .required("Choose first")
                        .validation_mode(FieldValidationMode::OnChange)
                        .on_state_change(cx.listener(|this, state: &FieldState, _, _| {
                            this.inner = Some(state.clone())
                        }))
                        .flex()
                        .flex_row_reverse()
                        .items_center()
                        .gap(px(8.)),
                    )
                    .item(
                        Field::new(
                            "composed-checks-last",
                            CheckboxGroupItem::new("checks-last", 1).size(px(16.)),
                        )
                        .disabled(self.item_disabled)
                        .label(choice_label("Last", "composed-checks-last-label"))
                        .flex()
                        .flex_row_reverse()
                        .items_center()
                        .gap(px(8.)),
                    )
                    .on_change(cx.listener(|this, values: &Vec<u8>, _, cx| {
                        if !this.reject {
                            this.values = values.clone();
                        }
                        cx.notify();
                    })),
            )
            .disabled(self.disabled)
            .label(choice_label("Choices", "composed-checks-outer-label"))
            .required("Choose a value")
            .validation_mode(FieldValidationMode::OnChange)
            .on_state_change(
                cx.listener(|this, state: &FieldState, _, _| this.outer = Some(state.clone())),
            )
            .flex()
            .flex_col()
        }
    }
    #[gpui::test]
    fn composed_checkbox_fields_preserve_parent_cycle_and_both_field_bindings(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| ComposedCheckboxes {
            values: vec![],
            disabled: false,
            item_disabled: false,
            read_only: false,
            reject: false,
            outer: None,
            inner: None,
        });
        draw(cx);
        click(cx, "composed-checks-first-label");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.values, vec![0]);
            for state in [view.outer.as_ref().unwrap(), view.inner.as_ref().unwrap()] {
                assert!(state.touched && state.dirty);
                assert_eq!(state.validity, FieldValidity::Valid);
            }
        });
        for expected in [vec![0, 1], vec![], vec![0]] {
            click(cx, "composed-checks-parent-label");
            draw(cx);
            cx.update(|_, cx| assert_eq!(view.read(cx).values, expected));
        }
        key(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).values, vec![0]));
        key(cx, "space");
        draw(cx);
        cx.update(|_, cx| assert_eq!(view.read(cx).values, vec![0, 1]));
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.reject = true;
                cx.notify();
            })
        });
        draw(cx);
        click(cx, "composed-checks-first-label");
        cx.update(|_, cx| assert_eq!(view.read(cx).values, vec![0, 1]));
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.reject = false;
                view.read_only = true;
                cx.notify();
            })
        });
        draw(cx);
        click(cx, "composed-checks-parent-label");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).values, vec![0, 1]));
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.read_only = false;
                view.disabled = true;
                cx.notify();
            })
        });
        draw(cx);
        click(cx, "composed-checks-last-label");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).values, vec![0, 1]));
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.disabled = false;
                view.values.clear();
                view.item_disabled = true;
                cx.notify();
            })
        });
        draw(cx);
        click(cx, "composed-checks-parent-label");
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).values,
                vec![0],
                "Parent must exclude values disabled by an item Field"
            )
        });
        click(cx, "composed-checks-last-label");
        cx.update(|_, cx| assert_eq!(view.read(cx).values, vec![0]));
    }
    fn probe_binding(
        interactions: Rc<Cell<usize>>,
        validations: Rc<Cell<usize>>,
    ) -> FieldControlBinding {
        FieldControlBinding {
            disabled: false,
            required: false,
            invalid: false,
            label: None,
            description: "".into(),
            targets: Rc::new(RefCell::new(Vec::new())),
            parent_targets: Vec::new(),
            interaction: Rc::new(move |_, _| interactions.set(interactions.get() + 1)),
            validation: Rc::new(move |_, _| validations.set(validations.get() + 1)),
            submit: None,
        }
    }
    #[gpui::test]
    fn composed_bindings_report_both_fields_without_retaining_focus_registries(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = cx.add_window_view(|_, _| gpui::Empty);
        cx.update(|window, cx| {
            let local_interactions = Rc::new(Cell::new(0));
            let parent_interactions = Rc::new(Cell::new(0));
            let local_validations = Rc::new(Cell::new(0));
            let parent_validations = Rc::new(Cell::new(0));
            let local = probe_binding(local_interactions.clone(), local_validations.clone());
            let parent = probe_binding(parent_interactions.clone(), parent_validations.clone());
            let local_targets = Rc::downgrade(&local.targets);
            let parent_targets = Rc::downgrade(&parent.targets);
            let binding = local.compose_with(parent);
            let focus = cx.focus_handle();
            binding.register_focus(&focus);
            binding.register_activation(&focus, binding.wrap_activation(Rc::new(|_, _, _| {})));
            binding.interacted(window, cx);
            binding.validate_control(window, cx);
            assert_eq!(local_interactions.get(), 1);
            assert_eq!(parent_interactions.get(), 1);
            assert_eq!(local_validations.get(), 1);
            assert_eq!(parent_validations.get(), 1);
            assert_eq!(local_targets.upgrade().unwrap().borrow().len(), 1);
            assert_eq!(parent_targets.upgrade().unwrap().borrow().len(), 1);
            drop(binding);
            assert!(local_targets.upgrade().is_none());
            assert!(parent_targets.upgrade().is_none());
        });
    }
    #[test]
    fn unregistered_group_items_reject_field_value_reads() {
        use std::panic::{AssertUnwindSafe, catch_unwind};
        assert!(
            catch_unwind(AssertUnwindSafe(
                || RadioItem::new("radio", 0u8).field_value()
            ))
            .is_err()
        );
        assert!(
            catch_unwind(AssertUnwindSafe(
                || CheckboxGroupItem::new("check", 0u8).field_value()
            ))
            .is_err()
        );
        assert!(
            catch_unwind(AssertUnwindSafe(|| crate::CheckboxGroupParent::new(
                "parent"
            )
            .field_value()))
            .is_err()
        );
    }
    struct SliderThresholdField {
        value: SliderValue,
        reject: bool,
        state: Option<FieldState>,
        actions: FieldActions,
    }
    impl Render for SliderThresholdField {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Field::new(
                "volume-field",
                Slider::new(
                    "volume",
                    self.value.clone(),
                    SliderScale::new(0., 100., 1., 10.),
                    SliderTrack::new(div()).w(px(200.)).h(px(4.)),
                )
                .w(px(200.))
                .h(px(24.))
                .thumb(SliderThumb::new("volume-thumb", "Volume").size(px(16.)))
                .on_change(cx.listener(
                    |this, change: &crate::SliderChange, _, cx| {
                        if !this.reject {
                            this.value = change.value.clone();
                        }
                        cx.notify();
                    },
                )),
            )
            .label(choice_label("Volume", "slider-threshold-label"))
            .validate(|value: &SliderValue| {
                if value.values()[0] < 20. {
                    vec!["Choose a volume of at least 20.".into()]
                } else {
                    vec![]
                }
            })
            .validation_mode(FieldValidationMode::OnChange)
            .actions(&self.actions)
            .on_state_change(
                cx.listener(|this, state: &FieldState, _, _| this.state = Some(state.clone())),
            )
            .flex()
            .flex_col()
        }
    }
    #[gpui::test]
    fn slider_custom_threshold_validates_accepted_values_and_preserves_rejected_values(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| SliderThresholdField {
            value: SliderValue::Single(19.),
            reject: false,
            state: None,
            actions: FieldActions::new(),
        });
        draw(cx);
        cx.update(|window, cx| view.read(cx).actions.validate(window));
        draw(cx);
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).state.as_ref().unwrap().validity,
                FieldValidity::Invalid(vec![FieldValidationError {
                    kind: FieldErrorKind::Custom,
                    message: "Choose a volume of at least 20.".into(),
                }])
            );
        });
        click(cx, "slider-threshold-label");
        key(cx, "right");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.value, SliderValue::Single(20.));
            assert_eq!(view.state.as_ref().unwrap().validity, FieldValidity::Valid);
        });
        key(cx, "left");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.value, SliderValue::Single(19.));
            assert!(view.state.as_ref().unwrap().invalid());
        });
        view.update(cx, |view, cx| {
            view.reject = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "right");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.value, SliderValue::Single(19.));
            assert!(view.state.as_ref().unwrap().invalid());
        });
        view.update(cx, |view, cx| {
            view.reject = false;
            cx.notify();
        });
        draw(cx);
        key(cx, "right");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.value, SliderValue::Single(20.));
            assert_eq!(view.state.as_ref().unwrap().validity, FieldValidity::Valid);
        });
    }
    struct RequiredInputField {
        value: SharedString,
        reject: bool,
        invalid: bool,
        external_errors: Vec<SharedString>,
        validator_calls: Rc<Cell<usize>>,
        actions: FieldActions,
        state: Option<FieldState>,
    }
    impl RequiredInputField {
        fn new() -> Self {
            Self {
                value: "".into(),
                reject: false,
                invalid: false,
                external_errors: Vec::new(),
                validator_calls: Rc::new(Cell::new(0)),
                actions: FieldActions::new(),
                state: None,
            }
        }
    }
    impl Render for RequiredInputField {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let calls = self.validator_calls.clone();
            div()
                .id("required-input-root")
                .tab_group()
                .flex()
                .flex_col()
                .child(
                    Field::new(
                        "required-input-field",
                        crate::Input::new("required-input", self.value.clone())
                            .w(px(200.))
                            .h(px(24.))
                            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                                if !this.reject {
                                    this.value = value.clone();
                                }
                                cx.notify();
                            })),
                    )
                    .label(choice_label("Value", "required-input-label"))
                    .validation_mode(FieldValidationMode::OnBlur)
                    .required("A value is required.")
                    .validate(move |value: &SharedString| {
                        calls.set(calls.get() + 1);
                        if value.len() < 3 {
                            vec!["Enter at least three characters.".into()]
                        } else {
                            Vec::new()
                        }
                    })
                    .external_errors(self.external_errors.clone())
                    .invalid(self.invalid)
                    .actions(&self.actions)
                    .on_state_change(cx.listener(
                        |this, state: &FieldState, _, cx| {
                            this.state = Some(state.clone());
                            cx.notify();
                        },
                    )),
                )
                .child(
                    Button::new("required-input-after")
                        .size(px(24.))
                        .child("After"),
                )
        }
    }

    #[gpui::test]
    fn required_revalidation_clears_owned_errors_on_accepted_input_without_custom_validation(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| RequiredInputField::new());
        draw(cx);
        cx.update(|window, cx| view.read(cx).actions.validate(window));
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.validator_calls.get(), 1);
            let FieldValidity::Invalid(errors) = &view.state.as_ref().unwrap().validity else {
                panic!("required and custom validation must have failed");
            };
            assert_eq!(
                errors.iter().map(|error| error.kind).collect::<Vec<_>>(),
                [FieldErrorKind::ValueMissing, FieldErrorKind::Custom]
            );
        });
        draw(cx);
        view.update(cx, |this, cx| {
            this.reject = true;
            cx.notify();
        });
        click(cx, "required-input-label");
        cx.simulate_input("x");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(view.value.is_empty());
            assert!(view.state.as_ref().unwrap().invalid());
            assert_eq!(view.validator_calls.get(), 1);
        });

        view.update(cx, |this, cx| {
            this.reject = false;
            cx.notify();
        });
        cx.simulate_input("x");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.value.as_ref(), "x");
            assert_eq!(view.state.as_ref().unwrap().validity, FieldValidity::Valid);
            assert_eq!(view.validator_calls.get(), 1);
        });

        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.validator_calls.get(), 2);
            let FieldValidity::Invalid(errors) = &view.state.as_ref().unwrap().validity else {
                panic!("custom validation resumes at blur");
            };
            assert_eq!(errors.len(), 1);
            assert_eq!(errors[0].kind, FieldErrorKind::Custom);
        });
    }

    #[gpui::test]
    fn required_revalidation_preserves_external_errors_and_explicit_invalidity(
        cx: &mut TestAppContext,
    ) {
        for (external_errors, invalid) in [
            (vec![SharedString::from("Server error.")], false),
            (Vec::new(), true),
        ] {
            let (view, cx) = cx.add_window_view(|_, _| {
                let mut view = RequiredInputField::new();
                view.external_errors = external_errors.clone();
                view.invalid = invalid;
                view
            });
            draw(cx);
            cx.update(|window, cx| view.read(cx).actions.validate(window));
            draw(cx);
            click(cx, "required-input-label");
            cx.simulate_input("x");
            draw(cx);
            cx.update(|_, cx| {
                let view = view.read(cx);
                assert_eq!(view.value.as_ref(), "x");
                assert_eq!(view.validator_calls.get(), 1);
                let FieldValidity::Invalid(errors) = &view.state.as_ref().unwrap().validity else {
                    panic!("external invalidity must remain owned by the caller");
                };
                assert_eq!(
                    errors
                        .iter()
                        .map(|error| error.message.clone())
                        .collect::<Vec<_>>(),
                    external_errors
                );
            });
        }
    }

    #[gpui::test]
    fn required_revalidation_preserves_missing_or_rejected_selection_and_clears_accepted_selection(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| harness(2));
        draw(cx);
        cx.update(|window, cx| view.read(cx).actions.validate(window));
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(view.radio.is_none());
            assert!(view.state.as_ref().unwrap().invalid());
        });
        view.update(cx, |this, cx| {
            this.reject = true;
            cx.notify();
        });
        click(cx, "field-label");
        key(cx, "space");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(view.radio.is_none());
            assert!(view.state.as_ref().unwrap().invalid());
        });
        view.update(cx, |this, cx| {
            this.reject = false;
            cx.notify();
        });
        key(cx, "space");
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.radio, Some(0));
            assert_eq!(view.state.as_ref().unwrap().validity, FieldValidity::Valid);
        });
    }

    #[derive(Clone, Debug, PartialEq)]
    struct DirtyHookValue {
        key: Option<u8>,
        metadata: &'static str,
    }
    type DirtyComparison = fn(&DirtyHookValue, &DirtyHookValue) -> bool;
    fn dirty_by_key(current: &DirtyHookValue, initial: &DirtyHookValue) -> bool {
        current.key != initial.key
    }
    fn dirty_by_raw_value(current: &DirtyHookValue, initial: &DirtyHookValue) -> bool {
        current != initial
    }
    fn unchanged_dirty_state(_: &DirtyHookValue, _: &DirtyHookValue) -> bool {
        false
    }
    #[derive(IntoElement)]
    struct DirtyHookControl {
        value: DirtyHookValue,
        compare: DirtyComparison,
        binding: Option<FieldControlBinding>,
    }
    impl FieldControl for DirtyHookControl {
        type Value = DirtyHookValue;
        fn field_value(&self) -> Self::Value {
            self.value.clone()
        }
        fn field_is_dirty(&self, current: &Self::Value, initial: &Self::Value) -> bool {
            (self.compare)(current, initial)
        }
        fn field_filled(&self) -> bool {
            self.value.key.is_some()
        }
        fn field_disabled(&self) -> bool {
            false
        }
        fn field_label_behavior(&self) -> FieldLabelBehavior {
            FieldLabelBehavior::Focus
        }
        fn with_field(mut self, binding: FieldControlBinding) -> Self {
            self.binding = Some(binding);
            self
        }
    }
    impl RenderOnce for DirtyHookControl {
        fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
            let element = div().id("dirty-hook-control").size(px(24.));
            self.binding
                .expect("Field supplies the control binding")
                .decorate(element)
        }
    }
    struct DirtyHookHarness {
        value: DirtyHookValue,
        compare: DirtyComparison,
        actions: FieldActions,
        states: Vec<FieldState>,
        validations: Rc<RefCell<Vec<DirtyHookValue>>>,
    }
    impl Render for DirtyHookHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let validations = self.validations.clone();
            Field::new(
                "dirty-hook-field",
                DirtyHookControl {
                    value: self.value.clone(),
                    compare: self.compare,
                    binding: None,
                },
            )
            .required("Choose a value.")
            .validation_mode(FieldValidationMode::OnChange)
            .validate(move |value| {
                validations.borrow_mut().push(value.clone());
                Vec::new()
            })
            .actions(&self.actions)
            .on_state_change(cx.listener(|view, state: &FieldState, _, cx| {
                view.states.push(state.clone());
                cx.notify();
            }))
        }
    }
    fn dirty_hook_harness(compare: DirtyComparison) -> DirtyHookHarness {
        DirtyHookHarness {
            value: DirtyHookValue {
                key: Some(1),
                metadata: "initial",
            },
            compare,
            actions: FieldActions::new(),
            states: Vec::new(),
            validations: Rc::default(),
        }
    }
    #[gpui::test]
    fn dirty_hook_recomputes_policy_without_suppressing_raw_validation_or_reset(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| dirty_hook_harness(dirty_by_key));
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.states.last().unwrap().dirty));
        view.update(cx, |view, cx| {
            view.value.metadata = "accepted metadata";
            cx.notify();
        });
        draw(cx);
        view.read_with(cx, |view, _| {
            assert!(!view.states.last().unwrap().dirty);
            assert_eq!(
                &*view.validations.borrow(),
                &[DirtyHookValue {
                    key: Some(1),
                    metadata: "accepted metadata"
                }]
            );
        });
        view.update(cx, |view, cx| {
            view.compare = dirty_by_raw_value;
            cx.notify();
        });
        draw(cx);
        view.read_with(cx, |view, _| {
            assert!(view.states.last().unwrap().dirty);
            assert_eq!(
                view.validations.borrow().len(),
                1,
                "Changing only dirty policy must not revalidate unchanged raw data"
            );
        });
        view.update(cx, |view, cx| {
            view.compare = dirty_by_key;
            cx.notify();
        });
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.states.last().unwrap().dirty));
        cx.update(|window, cx| view.read(cx).actions.reset(window));
        draw(cx);
        view.update(cx, |view, cx| {
            view.compare = dirty_by_raw_value;
            cx.notify();
        });
        draw(cx);
        view.read_with(cx, |view, _| {
            assert!(
                !view.states.last().unwrap().dirty,
                "Reset rebases the currently accepted raw value"
            );
            assert_eq!(view.value.metadata, "accepted metadata");
            assert_eq!(view.validations.borrow().len(), 1);
        });
        view.update(cx, |view, cx| {
            view.value.metadata = "after reset";
            cx.notify();
        });
        draw(cx);
        view.read_with(cx, |view, _| {
            assert!(view.states.last().unwrap().dirty);
            assert_eq!(
                view.validations.borrow().last().unwrap().metadata,
                "after reset"
            );
            assert_eq!(view.validations.borrow().len(), 2);
        });
    }
    #[gpui::test]
    fn dirty_hook_clean_result_preserves_raw_required_validation_history(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| dirty_hook_harness(unchanged_dirty_state));
        draw(cx);
        view.update(cx, |view, cx| {
            view.value.key = None;
            cx.notify();
        });
        draw(cx);
        view.read_with(cx, |view, _| {
            let state = view.states.last().unwrap();
            assert!(!state.dirty);
            assert!(!state.filled);
            let FieldValidity::Invalid(errors) = &state.validity else {
                panic!("Raw change history must expose the missing required value")
            };
            assert!(
                errors
                    .iter()
                    .any(|error| error.kind == FieldErrorKind::ValueMissing)
            );
            assert_eq!(view.validations.borrow().last().unwrap().key, None);
        });
        cx.update(|window, cx| view.read(cx).actions.reset(window));
        draw(cx);
        view.read_with(cx, |view, _| {
            let state = view.states.last().unwrap();
            assert!(!state.dirty);
            assert_eq!(state.validity, FieldValidity::Unchecked);
            assert_eq!(view.value.key, None);
        });
        cx.update(|window, cx| view.read(cx).actions.validate(window));
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.states.last().unwrap().invalid()));
    }
}
