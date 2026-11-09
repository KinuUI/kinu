use crate::{ElementContextScope, FieldState, FieldValidationMode};
use gpui::{
    AnyElement, App, ElementId, Entity, EntityId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, StyleRefinement,
    Styled, Window, div,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// Values projected by named fields. Missing selections and empty numeric inputs
/// are Empty; lists retain their individual typed values.
#[derive(Clone, Debug, PartialEq)]
pub enum FormValue {
    Text(SharedString),
    Number(f64),
    Boolean(bool),
    Mixed,
    Empty,
    List(Vec<FormValue>),
}
impl FormValue {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(value) => Some(value),
            _ => None,
        }
    }
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }
    pub fn as_boolean(&self) -> Option<bool> {
        match self {
            Self::Boolean(value) => Some(*value),
            _ => None,
        }
    }
    fn finite(&self) -> bool {
        match self {
            Self::Number(value) => value.is_finite(),
            Self::List(values) => values.iter().all(Self::finite),
            _ => true,
        }
    }
}
/// Converts a control's typed value into a submission value. Custom controls may
/// implement this trait or use Field::name_with to supply their own conversion.
pub trait FormFieldValue {
    fn to_form_value(&self) -> FormValue;
}
impl FormFieldValue for SharedString {
    fn to_form_value(&self) -> FormValue {
        FormValue::Text(self.clone())
    }
}
impl FormFieldValue for String {
    fn to_form_value(&self) -> FormValue {
        FormValue::Text(self.clone().into())
    }
}
impl FormFieldValue for bool {
    fn to_form_value(&self) -> FormValue {
        FormValue::Boolean(*self)
    }
}
impl FormFieldValue for f64 {
    fn to_form_value(&self) -> FormValue {
        FormValue::Number(*self)
    }
}
impl<T: FormFieldValue> FormFieldValue for Option<T> {
    fn to_form_value(&self) -> FormValue {
        self.as_ref()
            .map_or(FormValue::Empty, FormFieldValue::to_form_value)
    }
}
impl<T: FormFieldValue> FormFieldValue for Vec<T> {
    fn to_form_value(&self) -> FormValue {
        FormValue::List(self.iter().map(FormFieldValue::to_form_value).collect())
    }
}
impl<T: FormFieldValue> FormFieldValue for crate::Selection<T> {
    fn to_form_value(&self) -> FormValue {
        match self {
            Self::Single(value) => value.to_form_value(),
            Self::Multiple(values) => values.to_form_value(),
        }
    }
}
impl FormFieldValue for crate::CheckState {
    fn to_form_value(&self) -> FormValue {
        match self {
            Self::Checked => FormValue::Boolean(true),
            Self::Unchecked => FormValue::Boolean(false),
            Self::Mixed => FormValue::Mixed,
        }
    }
}
impl FormFieldValue for crate::SliderValue {
    fn to_form_value(&self) -> FormValue {
        match self {
            Self::Single(value) => FormValue::Number(*value),
            Self::Range(values) => values.to_form_value(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct FormEntry {
    pub name: SharedString,
    pub value: FormValue,
}
#[derive(Clone, Debug, PartialEq)]
pub struct FormValues {
    entries: Vec<FormEntry>,
}
impl FormValues {
    pub fn get(&self, name: &str) -> Option<&FormValue> {
        self.entries
            .iter()
            .find(|e| e.name.as_ref() == name)
            .map(|e| &e.value)
    }
    pub fn entries(&self) -> &[FormEntry] {
        &self.entries
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormError {
    pub field: SharedString,
    pub message: SharedString,
}
impl FormError {
    pub fn new(field: impl Into<SharedString>, message: impl Into<SharedString>) -> Self {
        let field = field.into();
        assert!(!field.is_empty(), "FormError: a field name is required");
        Self {
            field,
            message: message.into(),
        }
    }
}
/// A stable external-error response. Retain this value in application state;
/// create a new response when a server or action returns another set of errors.
#[derive(Clone)]
pub struct FormErrors(Rc<Vec<FormError>>);
impl FormErrors {
    pub fn new(errors: Vec<FormError>) -> Self {
        Self(Rc::new(
            errors
                .into_iter()
                .filter(|e| !e.message.is_empty())
                .collect(),
        ))
    }
}
impl Default for FormErrors {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}
impl PartialEq for FormErrors {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormSubmitReason {
    Button,
    Enter,
    Programmatic,
}
#[derive(Clone, Debug, PartialEq)]
pub struct FormSubmission {
    pub values: FormValues,
    pub reason: FormSubmitReason,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Submit(FormSubmitReason),
    ValidateAll,
    ValidateField(SharedString),
    FocusErrors,
}
/// Retain one controller per mounted Form. Commands queued before a frame are
/// processed together without discarding named validation requests.
#[derive(Clone)]
pub struct FormActions {
    request: Rc<Cell<u64>>,
    command: Rc<RefCell<Vec<Request>>>,
    owner: Rc<RefCell<Option<gpui::WeakEntity<Runtime>>>>,
}
impl FormActions {
    pub fn new() -> Self {
        Self {
            request: Rc::new(Cell::new(0)),
            command: Rc::new(RefCell::new(Vec::new())),
            owner: Rc::new(RefCell::new(None)),
        }
    }
    pub fn submit(&self, window: &mut Window) {
        self.request(Request::Submit(FormSubmitReason::Programmatic), window)
    }
    pub fn validate(&self, window: &mut Window) {
        self.request(Request::ValidateAll, window)
    }
    pub fn validate_field(&self, name: impl Into<SharedString>, window: &mut Window) {
        let name = name.into();
        assert!(
            !name.is_empty(),
            "FormActions::validate_field: a field name is required"
        );
        self.request(Request::ValidateField(name), window)
    }
    fn request(&self, command: Request, window: &mut Window) {
        self.command.borrow_mut().push(command);
        self.request.set(
            self.request
                .get()
                .checked_add(1)
                .expect("Form action sequence exhausted"),
        );
        window.refresh();
    }
}
impl Default for FormActions {
    fn default() -> Self {
        Self::new()
    }
}
pub(crate) type Interaction = Rc<dyn Fn(&mut Window, &mut App)>;
pub(crate) struct Target {
    pub focus: FocusHandle,
    pub select: Option<Interaction>,
}
pub(crate) struct Registration {
    pub id: EntityId,
    pub name: Option<SharedString>,
    pub entry: Option<FormEntry>,
    pub state: FieldState,
    pub targets: Rc<dyn Fn() -> Vec<Target>>,
    pub alive: Rc<dyn Fn() -> bool>,
}
type Submit = Rc<dyn Fn(&FormSubmission, &mut Window, &mut App)>;
struct Runtime {
    id: ElementId,
    fields: Vec<Registration>,
    epoch: u64,
    revision: u64,
    submit_count: u64,
    pending: Vec<Request>,
    actions_sequence: u64,
    source_errors: Option<FormErrors>,
    errors: Vec<FormError>,
    awaiting_errors: bool,
    submit: Option<Submit>,
    finalize_scheduled: bool,
}
impl Runtime {
    fn request(&mut self, request: Request, window: &mut Window, cx: &mut gpui::Context<Self>) {
        if self.pending.contains(&request) {
            return;
        }
        if matches!(request, Request::Submit(_))
            && !self.pending.iter().any(|r| matches!(r, Request::Submit(_)))
        {
            self.submit_count = self
                .submit_count
                .checked_add(1)
                .expect("Form submit sequence exhausted");
        }
        self.epoch = self
            .epoch
            .checked_add(1)
            .expect("Form validation sequence exhausted");
        self.pending.push(request);
        self.fields.clear();
        window.refresh();
        cx.notify();
    }
    fn register(&mut self, registration: Registration) {
        self.fields.retain(|field| (field.alive)());
        if let Some(index) = self
            .fields
            .iter()
            .position(|field| field.id == registration.id)
        {
            self.fields[index] = registration;
        } else {
            self.fields.push(registration);
        }
    }
}
#[derive(Clone, PartialEq)]
pub(crate) struct FormContext {
    runtime: Entity<Runtime>,
    pub mode: FieldValidationMode,
    pub epoch: u64,
    pub revision: u64,
    pub submit_count: u64,
    pub requests: Vec<Request>,
}
impl FormContext {
    pub fn identity(&self) -> EntityId {
        self.runtime.entity_id()
    }
    pub fn register(&self, registration: Registration, cx: &mut App) {
        self.runtime
            .update(cx, |form, _| form.register(registration));
    }
    pub fn errors(&self, name: &str, cx: &App) -> Vec<SharedString> {
        self.runtime
            .read(cx)
            .errors
            .iter()
            .filter(|e| e.field.as_ref() == name)
            .map(|e| e.message.clone())
            .collect()
    }
    pub fn clear_errors(&self, name: &str, window: &mut Window, cx: &mut App) {
        self.runtime.update(cx, |form, cx| {
            let count = form.errors.len();
            form.errors.retain(|e| e.field.as_ref() != name);
            if count != form.errors.len() {
                form.revision = form
                    .revision
                    .checked_add(1)
                    .expect("Form error sequence exhausted");
                window.refresh();
                cx.notify();
            }
        });
    }
    pub fn submit_action(&self, reason: FormSubmitReason) -> Interaction {
        let runtime = self.runtime.downgrade();
        Rc::new(move |window, cx| {
            if let Some(runtime) = runtime.upgrade() {
                runtime.update(cx, |form, cx| {
                    form.request(Request::Submit(reason), window, cx)
                });
            }
        })
    }
}
pub(crate) fn submit_action(window: &Window, reason: FormSubmitReason) -> Option<Interaction> {
    window
        .element_context::<FormContext>()
        .map(|context| context.submit_action(reason))
}

/// Coordinates named fields and synchronous validation. Values remain owned by
/// the application. A valid submission invokes the caller's handler; Form does
/// not perform network requests or persist data.
#[derive(IntoElement)]
pub struct Form {
    id: ElementId,
    element: gpui::Div,
    mode: FieldValidationMode,
    label: Option<SharedString>,
    errors: Option<FormErrors>,
    actions: Option<FormActions>,
    submit: Option<Submit>,
}
impl Form {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            id: id.clone(),
            element: div(),
            mode: FieldValidationMode::OnSubmit,
            label: None,
            errors: None,
            actions: None,
            submit: None,
        }
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn validation_mode(mut self, mode: FieldValidationMode) -> Self {
        self.mode = mode;
        self
    }
    pub fn errors(mut self, errors: &FormErrors) -> Self {
        self.errors = Some(errors.clone());
        self
    }
    pub fn actions(mut self, actions: &FormActions) -> Self {
        self.actions = Some(actions.clone());
        self
    }
    pub fn on_submit(
        mut self,
        submit: impl Fn(&FormSubmission, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.submit = Some(Rc::new(submit));
        self
    }
}
impl Styled for Form {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for Form {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children)
    }
}
impl RenderOnce for Form {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        assert!(
            window.element_context::<FormContext>().is_none(),
            "Form {}: nested forms are not supported",
            self.id
        );
        let runtime =
            window.use_keyed_state((self.id.clone(), "form-runtime"), cx, |_, _| Runtime {
                id: self.id.clone(),
                fields: Vec::new(),
                epoch: 0,
                revision: 0,
                submit_count: 0,
                pending: Vec::new(),
                actions_sequence: 0,
                source_errors: None,
                errors: Vec::new(),
                awaiting_errors: false,
                submit: None,
                finalize_scheduled: false,
            });
        runtime.update(cx, |form, cx| {
            form.submit = self.submit;
            if self.errors != form.source_errors {
                form.errors = self
                    .errors
                    .as_ref()
                    .map_or_else(Vec::new, |errors| errors.0.as_ref().clone());
                form.source_errors = self.errors;
                form.revision = form
                    .revision
                    .checked_add(1)
                    .expect("Form error sequence exhausted");
                let focus_errors = form.awaiting_errors && !form.errors.is_empty();
                form.awaiting_errors = false;
                if focus_errors {
                    form.request(Request::FocusErrors, window, cx);
                }
            }
            if let Some(actions) = self.actions {
                if let Some(owner) = actions
                    .owner
                    .borrow()
                    .as_ref()
                    .and_then(|owner| owner.upgrade())
                {
                    assert_eq!(
                        owner.entity_id(),
                        cx.entity_id(),
                        "FormActions controls one mounted Form; give each Form its own actions"
                    );
                }
                *actions.owner.borrow_mut() = Some(cx.entity().downgrade());
                let sequence = actions.request.get();
                if sequence != form.actions_sequence {
                    form.actions_sequence = sequence;
                    for command in std::mem::take(&mut *actions.command.borrow_mut()) {
                        form.request(command, window, cx);
                    }
                }
            }
        });
        let form = runtime.read(cx);
        let context = FormContext {
            runtime: runtime.clone(),
            mode: self.mode,
            epoch: form.epoch,
            revision: form.revision,
            submit_count: form.submit_count,
            requests: form.pending.clone(),
        };
        let element = self
            .element
            .on_children_prepainted(move |_, window, cx| {
                let schedule = runtime.update(cx, |form, _| {
                    if !form.pending.is_empty() && !form.finalize_scheduled {
                        form.finalize_scheduled = true;
                        true
                    } else {
                        false
                    }
                });
                if schedule {
                    let runtime = runtime.clone();
                    window.defer(cx, move |window, cx| finalize(&runtime, window, cx));
                }
            })
            .id(self.id)
            .role(Role::Form);
        let element = match self.label {
            Some(label) => element.aria_label(label),
            None => element,
        };
        ElementContextScope::new(context, element)
    }
}
fn finalize(runtime: &Entity<Runtime>, window: &mut Window, cx: &mut App) {
    let result = runtime.update(cx, |form, cx| {
        form.finalize_scheduled = false;
        let requests = std::mem::take(&mut form.pending);
        if requests.is_empty() {
            return None;
        }
        for request in &requests {
            if let Request::ValidateField(name) = request {
                assert!(
                    form.fields.iter().any(|f| f.name.as_ref() == Some(name)),
                    "Form {}: cannot validate unregistered field {name:?}",
                    form.id
                );
            }
        }
        let mut values = Vec::<FormEntry>::new();
        let mut invalid = false;
        let mut targets = Vec::new();
        for field in &form.fields {
            if field.state.disabled {
                continue;
            }
            if let Some(entry) = &field.entry {
                assert!(
                    !values.iter().any(|e| e.name == entry.name),
                    "Form {}: duplicate field name {:?}",
                    form.id,
                    entry.name
                );
                assert!(
                    entry.value.finite(),
                    "Form {}: nonfinite submission value for {:?}: {:?}",
                    form.id,
                    entry.name,
                    entry.value
                );
                values.push(entry.clone());
            }
            if field.state.invalid() {
                invalid = true;
                targets.extend((field.targets)());
            }
        }
        let focus = requests
            .iter()
            .any(|r| matches!(r, Request::Submit(_) | Request::FocusErrors));
        let reason = requests.iter().find_map(|r| match r {
            Request::Submit(reason) => Some(*reason),
            _ => None,
        });
        let submission = reason.filter(|_| !invalid).map(|reason| {
            form.awaiting_errors = true;
            FormSubmission {
                values: FormValues { entries: values },
                reason,
            }
        });
        cx.notify();
        Some((focus, targets, submission, form.submit.clone()))
    });
    if let Some((focus, targets, submission, submit)) = result {
        if focus {
            let handles = targets.iter().map(|t| t.focus.clone()).collect::<Vec<_>>();
            if let Some(first) = window.first_in_focus_order(&handles) {
                first.focus(window, cx);
                if let Some(select) = targets
                    .iter()
                    .find(|t| t.focus == first)
                    .and_then(|t| t.select.clone())
                {
                    select(window, cx);
                }
            }
        }
        if let (Some(submission), Some(submit)) = (submission, submit) {
            submit(&submission, window, cx);
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn selection_form_values_preserve_cardinality_order_and_empty_shape() {
        use super::{FormFieldValue, FormValue};
        use crate::Selection;
        assert_eq!(
            Selection::<String>::Single(None).to_form_value(),
            FormValue::Empty
        );
        assert_eq!(
            Selection::<String>::Multiple(Vec::new()).to_form_value(),
            FormValue::List(Vec::new())
        );
        assert_eq!(
            Selection::Single(Some(String::from("Fuji"))).to_form_value(),
            FormValue::Text("Fuji".into())
        );
        assert_eq!(
            Selection::Multiple(vec![String::from("TypeScript"), String::from("JavaScript")])
                .to_form_value(),
            FormValue::List(vec![
                FormValue::Text("TypeScript".into()),
                FormValue::Text("JavaScript".into())
            ])
        );
    }
    use super::*;
    use crate::{
        Button, ButtonType, Field, FieldError, FieldErrorMatch, FieldLabel, Fieldset, Input,
        NumberField, NumberFieldInput,
        test_support::{draw as draw_frame, key},
    };
    use gpui::{AppContext, Context, Render, TestAppContext, VisualTestContext, deferred, px};
    #[derive(Clone, Copy)]
    enum Extra {
        None,
        Input,
        Number,
    }
    struct Harness {
        first: SharedString,
        second: SharedString,
        disabled: bool,
        show_second: bool,
        reverse: bool,
        reject: bool,
        cancel: bool,
        mode: FieldValidationMode,
        second_mode: Option<FieldValidationMode>,
        errors: FormErrors,
        actions: FormActions,
        submissions: Vec<FormSubmission>,
        ordinary: usize,
        first_focus: FocusHandle,
        second_focus: FocusHandle,
        extra_focus: FocusHandle,
        first_state: Option<FieldState>,
        second_state: Option<FieldState>,
        extra: Extra,
    }
    fn required_text(value: &SharedString) -> Vec<SharedString> {
        if !value.is_empty() && value.chars().count() < 3 {
            vec!["Use at least three characters".into()]
        } else {
            Vec::new()
        }
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let first = Field::new(
                "first-field",
                Input::new("first", self.first.clone())
                    .track_focus(&self.first_focus)
                    .w(px(200.))
                    .h(px(32.))
                    .on_change(cx.listener(|v, value: &SharedString, _, cx| {
                        if !v.reject {
                            v.first = value.clone();
                        }
                        cx.notify();
                    })),
            )
            .name("first")
            .label(FieldLabel::new("First"))
            .required("First is required")
            .validate(required_text)
            .error(FieldError::new(FieldErrorMatch::Invalid))
            .flex()
            .flex_col()
            .on_state_change(cx.listener(|v, state: &FieldState, _, cx| {
                v.first_state = Some(state.clone());
                cx.notify();
            }));
            let mut second = Field::new(
                "second-field",
                Input::new("second", self.second.clone())
                    .track_focus(&self.second_focus)
                    .w(px(200.))
                    .h(px(32.))
                    .on_change(cx.listener(|v, value: &SharedString, _, cx| {
                        v.second = value.clone();
                        cx.notify();
                    })),
            )
            .name("second")
            .label(FieldLabel::new("Second"))
            .required("Second is required")
            .validate(required_text)
            .error(FieldError::new(FieldErrorMatch::Invalid))
            .flex()
            .flex_col()
            .on_state_change(cx.listener(|v, state: &FieldState, _, cx| {
                v.second_state = Some(state.clone());
                cx.notify();
            }));
            if let Some(mode) = self.second_mode {
                second = second.validation_mode(mode);
            }
            let second = Fieldset::new("second-group")
                .disabled(self.disabled)
                .child(second)
                .into_any_element();
            let first = div().child(first).into_any_element();
            let mut fields = if self.reverse {
                vec![second, first]
            } else {
                vec![first, second]
            };
            if !self.show_second {
                if self.reverse {
                    fields.remove(0);
                } else {
                    fields.pop();
                }
            }
            let mut submit = Button::new("submit")
                .button_type(ButtonType::Submit)
                .w(px(100.))
                .h(px(32.))
                .child("Submit")
                .on_click(cx.listener(|v, _, window, _| {
                    if v.cancel {
                        window.prevent_default();
                    }
                }));
            submit.control.element = submit.control.element.debug_selector(|| "submit".into());
            let mut ordinary = Button::new("ordinary")
                .w(px(100.))
                .h(px(32.))
                .child("Ordinary")
                .on_click(cx.listener(|v, _, _, cx| {
                    v.ordinary += 1;
                    cx.notify();
                }));
            ordinary.control.element = ordinary
                .control
                .element
                .debug_selector(|| "ordinary".into());
            let mut form = Form::new("form")
                .accessibility_label("Example")
                .actions(&self.actions)
                .errors(&self.errors)
                .validation_mode(self.mode)
                .flex()
                .flex_col()
                .children(fields)
                .on_submit(cx.listener(|v, event: &FormSubmission, _, cx| {
                    v.submissions.push(event.clone());
                    cx.notify();
                }));
            form = match self.extra {
                Extra::None => form,
                Extra::Input => form.child(
                    Input::new("bare", "bare")
                        .track_focus(&self.extra_focus)
                        .w(px(100.))
                        .h(px(32.)),
                ),
                Extra::Number => form.child(
                    NumberField::new("bare-number", Some(5.))
                        .track_focus(&self.extra_focus)
                        .input(NumberFieldInput::new().w(px(100.)).h(px(32.))),
                ),
            };
            div().tab_group().child(form.child(submit).child(ordinary))
        }
    }
    fn setup(cx: &mut TestAppContext) -> (Entity<Harness>, &mut VisualTestContext) {
        let (v, cx) = cx.add_window_view(|_, cx| Harness {
            first: "".into(),
            second: "".into(),
            disabled: false,
            show_second: true,
            reverse: false,
            reject: false,
            cancel: false,
            mode: FieldValidationMode::OnSubmit,
            second_mode: None,
            errors: FormErrors::default(),
            actions: FormActions::new(),
            submissions: Vec::new(),
            ordinary: 0,
            first_focus: cx.focus_handle(),
            second_focus: cx.focus_handle(),
            extra_focus: cx.focus_handle(),
            first_state: None,
            second_state: None,
            extra: Extra::None,
        });
        draw(cx);
        (v, cx)
    }
    fn draw(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            draw_frame(cx);
            cx.run_until_parked();
        }
    }
    fn focus(handle: FocusHandle, cx: &mut VisualTestContext) {
        cx.update(|w, cx| {
            w.activate_window();
            handle.focus(w, cx);
        });
        draw(cx);
    }
    fn submit(v: &Entity<Harness>, cx: &mut VisualTestContext) {
        cx.update(|w, cx| v.read(cx).actions.submit(w));
        draw(cx);
    }
    fn fill(v: &Entity<Harness>, cx: &mut VisualTestContext) {
        v.update(cx, |v, cx| {
            v.first = "one".into();
            v.second = "two".into();
            cx.notify();
        });
        draw(cx);
    }
    fn click(selector: &'static str, cx: &mut VisualTestContext) {
        let p = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(p, gpui::Modifiers::default());
        draw(cx);
    }
    fn primary(key: &str) -> String {
        format!(
            "{}-{key}",
            if cfg!(target_os = "macos") {
                "cmd"
            } else {
                "ctrl"
            }
        )
    }
    #[gpui::test]
    fn invalid_submit_validates_all_focuses_and_selects_first_then_submits(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = setup(cx);
        v.update(cx, |v, cx| {
            v.first = "ab".into();
            cx.notify();
        });
        draw(cx);
        submit(&v, cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(v.submissions.is_empty());
            assert!(v.first_state.as_ref().unwrap().invalid());
            assert!(v.second_state.as_ref().unwrap().invalid());
            assert!(v.first_focus.is_focused(w));
        });
        key(cx, &primary("c"));
        cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text(), Some("ab".into())));
        cx.simulate_input("one");
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.first, "one");
            assert!(!v.first_state.as_ref().unwrap().invalid());
            assert!(v.second_state.as_ref().unwrap().invalid());
        });
        let f = cx.update(|_, cx| v.read(cx).second_focus.clone());
        focus(f, cx);
        cx.simulate_input("two");
        draw(cx);
        submit(&v, cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.submissions.len(), 1);
            let s = &v.submissions[0];
            assert_eq!(s.reason, FormSubmitReason::Programmatic);
            assert_eq!(
                s.values.get("first").and_then(FormValue::as_text),
                Some("one")
            );
            assert_eq!(
                s.values.get("second").and_then(FormValue::as_text),
                Some("two")
            );
        });
    }
    #[gpui::test]
    fn native_submit_button_enter_and_cancelled_click(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        fill(&v, cx);
        click("ordinary", cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.ordinary, 1);
            assert!(v.submissions.is_empty());
        });
        click("submit", cx);
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).submissions.last().unwrap().reason,
                FormSubmitReason::Button
            )
        });
        let f = cx.update(|_, cx| v.read(cx).first_focus.clone());
        focus(f, cx);
        key(cx, "enter");
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.submissions.len(), 2);
            assert_eq!(
                v.submissions.last().unwrap().reason,
                FormSubmitReason::Enter
            );
        });
        v.update(cx, |v, cx| {
            v.cancel = true;
            cx.notify();
        });
        draw(cx);
        click("submit", cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).submissions.len(), 2));
    }
    #[gpui::test]
    fn disabled_and_unmounted_fields_are_excluded_and_latest_accepted_values_are_used(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = setup(cx);
        v.update(cx, |v, cx| {
            v.first = "one".into();
            v.disabled = true;
            cx.notify();
        });
        submit(&v, cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            let s = v.submissions.last().unwrap();
            assert_eq!(s.values.entries().len(), 1);
            assert_eq!(s.values.get("second"), None);
        });
        v.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        draw(cx);
        submit(&v, cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).submissions.len(), 1));
        v.update(cx, |v, cx| {
            v.show_second = false;
            v.first = "latest".into();
            cx.notify();
        });
        submit(&v, cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.submissions.len(), 2);
            assert_eq!(
                v.submissions
                    .last()
                    .unwrap()
                    .values
                    .get("first")
                    .and_then(FormValue::as_text),
                Some("latest")
            );
        });
        v.update(cx, |v, cx| {
            v.reject = true;
            cx.notify();
        });
        draw(cx);
        let f = cx.update(|_, cx| v.read(cx).first_focus.clone());
        focus(f, cx);
        key(cx, &primary("a"));
        cx.simulate_input("rejected");
        draw(cx);
        submit(&v, cx);
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx)
                    .submissions
                    .last()
                    .unwrap()
                    .values
                    .get("first")
                    .and_then(FormValue::as_text),
                Some("latest")
            )
        });
    }
    #[gpui::test]
    fn field_validation_mode_overrides_form_and_targeted_validation_does_not_submit(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = setup(cx);
        v.update(cx, |v, cx| {
            v.mode = FieldValidationMode::OnChange;
            v.second_mode = Some(FieldValidationMode::OnBlur);
            cx.notify();
        });
        draw(cx);
        let f = cx.update(|_, cx| v.read(cx).first_focus.clone());
        focus(f, cx);
        cx.simulate_input("a");
        draw(cx);
        cx.update(|_, cx| assert!(v.read(cx).first_state.as_ref().unwrap().invalid()));
        let f = cx.update(|_, cx| v.read(cx).second_focus.clone());
        focus(f, cx);
        cx.simulate_input("b");
        draw(cx);
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).second_state.as_ref().unwrap().validity,
                crate::FieldValidity::Unchecked
            )
        });
        let f = cx.update(|_, cx| v.read(cx).first_focus.clone());
        focus(f, cx);
        cx.update(|_, cx| assert!(v.read(cx).second_state.as_ref().unwrap().invalid()));
        let (v, cx) = setup(&mut cx.cx);
        cx.update(|w, cx| v.read(cx).actions.validate_field("second", w));
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert!(!v.first_state.as_ref().unwrap().invalid());
            assert!(v.second_state.as_ref().unwrap().invalid());
            assert!(v.submissions.is_empty());
        });
    }
    #[gpui::test]
    fn external_errors_clear_on_accepted_change_and_fresh_responses_reapply(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = setup(cx);
        fill(&v, cx);
        v.update(cx, |v, cx| {
            v.errors = FormErrors::new(vec![FormError::new("first", "Already taken")]);
            cx.notify();
        });
        draw(cx);
        submit(&v, cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(v.submissions.is_empty());
            assert!(v.first_focus.is_focused(w));
        });
        cx.simulate_input("fresh");
        draw(cx);
        cx.update(|_, cx| assert!(!v.read(cx).first_state.as_ref().unwrap().invalid()));
        v.update(cx, |_, cx| cx.notify());
        draw(cx);
        cx.update(|_, cx| assert!(!v.read(cx).first_state.as_ref().unwrap().invalid()));
        submit(&v, cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).submissions.len(), 1));
        let f = cx.update(|_, cx| v.read(cx).second_focus.clone());
        focus(f, cx);
        v.update(cx, |v, cx| {
            v.errors = FormErrors::new(vec![FormError::new("first", "Already taken")]);
            cx.notify();
        });
        draw(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(v.first_state.as_ref().unwrap().invalid());
            assert!(v.first_focus.is_focused(w));
            assert_eq!(v.submissions.len(), 1);
        });
    }
    #[gpui::test]
    fn first_invalid_follows_current_focus_order_after_reordering(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        submit(&v, cx);
        cx.update(|w, cx| assert!(v.read(cx).first_focus.is_focused(w)));
        v.update(cx, |v, cx| {
            v.reverse = true;
            cx.notify();
        });
        draw(cx);
        submit(&v, cx);
        cx.update(|w, cx| assert!(v.read(cx).second_focus.is_focused(w)));
    }
    #[gpui::test]
    fn bare_text_and_number_inputs_can_request_form_submission(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        fill(&v, cx);
        for extra in [Extra::Input, Extra::Number] {
            v.update(cx, |v, cx| {
                v.extra = extra;
                cx.notify();
            });
            draw(cx);
            let f = cx.update(|_, cx| v.read(cx).extra_focus.clone());
            focus(f, cx);
            key(cx, "enter");
            draw(cx);
        }
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.submissions.len(), 2);
            assert!(
                v.submissions
                    .iter()
                    .all(|s| s.reason == FormSubmitReason::Enter)
            );
        });
    }
    struct CachedField {
        focus: FocusHandle,
        renders: usize,
    }
    impl Render for CachedField {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            Field::new(
                "cached-field",
                Input::new("cached", "")
                    .track_focus(&self.focus)
                    .w(px(200.))
                    .h(px(32.)),
            )
            .name("cached")
            .required("Required")
            .error(FieldError::new(FieldErrorMatch::Invalid))
            .flex()
            .flex_col()
        }
    }
    struct CachedRoot {
        child: Entity<CachedField>,
        show: bool,
        actions: FormActions,
        submissions: usize,
    }
    impl Render for CachedRoot {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Form::new("cached-form")
                .actions(&self.actions)
                .on_submit(cx.listener(|v, _, _, cx| {
                    v.submissions += 1;
                    cx.notify();
                }))
                .child(if self.show {
                    deferred(
                        self.child
                            .clone()
                            .cached(StyleRefinement::default().w(px(200.)).h(px(100.))),
                    )
                    .into_any_element()
                } else {
                    div().into_any_element()
                })
        }
    }
    #[gpui::test]
    fn deferred_cached_fields_register_validate_and_unregister_without_stale_submission(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = cx.add_window_view(|_, cx| CachedRoot {
            child: cx.new(|cx| CachedField {
                focus: cx.focus_handle(),
                renders: 0,
            }),
            show: true,
            actions: FormActions::new(),
            submissions: 0,
        });
        draw(cx);
        cx.update(|w, cx| v.read(cx).actions.submit(w));
        draw(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert_eq!(v.submissions, 0);
            assert!(v.child.read(cx).focus.is_focused(w));
            assert!(v.child.read(cx).renders > 1);
        });
        v.update(cx, |v, cx| {
            v.show = false;
            cx.notify();
        });
        cx.update(|w, cx| v.read(cx).actions.submit(w));
        draw(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).submissions, 1));
    }
    #[test]
    fn typed_form_values_preserve_empty_mixed_lists_and_custom_projection() {
        assert_eq!(None::<SharedString>.to_form_value(), FormValue::Empty);
        assert_eq!(crate::CheckState::Mixed.to_form_value(), FormValue::Mixed);
        assert_eq!(
            crate::SliderValue::Range(vec![1., 2.]).to_form_value(),
            FormValue::List(vec![FormValue::Number(1.), FormValue::Number(2.)])
        );
        assert_eq!(
            vec![SharedString::from("A"), SharedString::from("B")].to_form_value(),
            FormValue::List(vec![
                FormValue::Text("A".into()),
                FormValue::Text("B".into())
            ])
        );
        let _field = Field::new("choice", crate::RadioGroup::<u8>::new("radio", Some(2)))
            .name_with("choice", |value| {
                value.map_or(FormValue::Empty, |v| FormValue::Text(v.to_string().into()))
            });
    }
    #[gpui::test]
    fn named_native_values_and_custom_choices_are_projected_without_type_erasure(
        cx: &mut TestAppContext,
    ) {
        struct Data {
            actions: FormActions,
            submission: Option<FormSubmission>,
        }
        impl Render for Data {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                Form::new("data")
                    .actions(&self.actions)
                    .flex()
                    .flex_col()
                    .child(
                        Field::new(
                            "text",
                            Input::new("text-input", "日本語🙂").w(px(200.)).h(px(32.)),
                        )
                        .name("text"),
                    )
                    .child(
                        Field::new(
                            "check",
                            crate::Checkbox::new("check-input", crate::CheckState::Unchecked)
                                .size(px(20.)),
                        )
                        .name("enabled"),
                    )
                    .child(
                        Field::new(
                            "amount",
                            NumberField::new("amount-input", Some(12.5))
                                .input(NumberFieldInput::new().w(px(100.)).h(px(32.))),
                        )
                        .name("amount"),
                    )
                    .child(
                        Field::new(
                            "choice",
                            crate::RadioGroup::new("choice-input", Some(2u8))
                                .item(crate::RadioItem::new("two", 2u8).size(px(20.))),
                        )
                        .name_with("choice", |value| {
                            value
                                .map_or(FormValue::Empty, |v| FormValue::Text(v.to_string().into()))
                        }),
                    )
                    .child(
                        Field::new(
                            "choices",
                            crate::CheckboxGroup::new(
                                "choices-input",
                                vec![SharedString::from("A")],
                            )
                            .item(
                                crate::CheckboxGroupItem::new("A", SharedString::from("A"))
                                    .size(px(20.)),
                            ),
                        )
                        .name("choices"),
                    )
                    .child(
                        Field::new("skipped", Input::new("skip-input", "skip"))
                            .name("skipped")
                            .disabled(true),
                    )
                    .on_submit(cx.listener(|v, submission: &FormSubmission, _, cx| {
                        v.submission = Some(submission.clone());
                        cx.notify();
                    }))
            }
        }
        let (v, cx) = cx.add_window_view(|_, _| Data {
            actions: FormActions::new(),
            submission: None,
        });
        draw(cx);
        cx.update(|w, cx| v.read(cx).actions.submit(w));
        draw(cx);
        cx.update(|_, cx| {
            let s = v.read(cx).submission.as_ref().unwrap();
            assert_eq!(s.values.entries().len(), 5);
            assert_eq!(
                s.values.get("text").and_then(FormValue::as_text),
                Some("日本語🙂")
            );
            assert_eq!(s.values.get("enabled"), Some(&FormValue::Boolean(false)));
            assert_eq!(s.values.get("amount"), Some(&FormValue::Number(12.5)));
            assert_eq!(
                s.values.get("choice").and_then(FormValue::as_text),
                Some("2")
            );
            assert_eq!(
                s.values.get("choices"),
                Some(&FormValue::List(vec![FormValue::Text("A".into())]))
            );
            assert_eq!(s.values.get("skipped"), None);
        });
    }
    #[gpui::test]
    fn invalid_fields_without_focus_targets_block_submission_but_do_not_hide_later_focus_targets(
        cx: &mut TestAppContext,
    ) {
        struct NoFocus {
            binding: Option<crate::FieldControlBinding>,
        }
        impl crate::FieldControl for NoFocus {
            type Value = bool;
            fn field_value(&self) -> bool {
                false
            }
            fn field_filled(&self) -> bool {
                false
            }
            fn field_disabled(&self) -> bool {
                false
            }
            fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
                crate::FieldLabelBehavior::Focus
            }
            fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
                self.binding = Some(binding);
                self
            }
        }
        impl IntoElement for NoFocus {
            type Element = gpui::Stateful<gpui::Div>;
            fn into_element(self) -> Self::Element {
                let element = div().id("no-focus").role(Role::Group);
                self.binding
                    .expect("field binding installed")
                    .decorate(element)
            }
        }
        struct Root {
            actions: FormActions,
            focus: FocusHandle,
            count: usize,
        }
        impl Render for Root {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                Form::new("no-focus-form")
                    .actions(&self.actions)
                    .flex()
                    .flex_col()
                    .child(
                        Field::new("unfocusable", NoFocus { binding: None }).required("Required"),
                    )
                    .child(
                        Field::new(
                            "other",
                            Input::new("other-input", "")
                                .track_focus(&self.focus)
                                .w(px(200.))
                                .h(px(32.)),
                        )
                        .required("Required"),
                    )
                    .on_submit(cx.listener(|v, _, _, cx| {
                        v.count += 1;
                        cx.notify();
                    }))
            }
        }
        let (v, cx) = cx.add_window_view(|_, cx| Root {
            actions: FormActions::new(),
            focus: cx.focus_handle(),
            count: 0,
        });
        draw(cx);
        cx.update(|w, cx| v.read(cx).actions.submit(w));
        draw(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert_eq!(v.count, 0);
            assert!(v.focus.is_focused(w));
        });
    }
    #[gpui::test]
    fn sibling_forms_keep_their_registries_and_errors_separate(cx: &mut TestAppContext) {
        struct Siblings {
            left: FormActions,
            right: FormActions,
            left_count: usize,
            right_count: usize,
        }
        impl Render for Siblings {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .flex_col()
                    .child(
                        Form::new("left")
                            .actions(&self.left)
                            .child(
                                Field::new(
                                    "left-field",
                                    Input::new("left-input", "").w(px(100.)).h(px(32.)),
                                )
                                .name("same-name")
                                .required("Required"),
                            )
                            .on_submit(cx.listener(|v, _, _, cx| {
                                v.left_count += 1;
                                cx.notify();
                            })),
                    )
                    .child(
                        Form::new("right")
                            .actions(&self.right)
                            .child(
                                Field::new(
                                    "right-field",
                                    Input::new("right-input", "ready").w(px(100.)).h(px(32.)),
                                )
                                .name("same-name")
                                .required("Required"),
                            )
                            .on_submit(cx.listener(|v, _, _, cx| {
                                v.right_count += 1;
                                cx.notify();
                            })),
                    )
            }
        }
        let (v, cx) = cx.add_window_view(|_, _| Siblings {
            left: FormActions::new(),
            right: FormActions::new(),
            left_count: 0,
            right_count: 0,
        });
        draw(cx);
        cx.update(|w, cx| v.read(cx).left.submit(w));
        draw(cx);
        cx.update(|w, cx| v.read(cx).right.submit(w));
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.left_count, 0);
            assert_eq!(v.right_count, 1);
        });
    }
    #[gpui::test]
    fn queued_validation_requests_are_preserved_and_submit_once(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        cx.update(|w, cx| {
            let actions = &v.read(cx).actions;
            actions.validate_field("first", w);
            actions.validate_field("second", w);
        });
        draw(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert!(v.first_state.as_ref().unwrap().invalid());
            assert!(v.second_state.as_ref().unwrap().invalid());
            assert!(v.submissions.is_empty());
        });
        fill(&v, cx);
        cx.update(|w, cx| {
            let actions = &v.read(cx).actions;
            actions.validate(w);
            actions.submit(w);
        });
        draw(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).submissions.len(), 1));
    }
    #[gpui::test]
    fn empty_error_response_completes_submission_without_later_focus_theft(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = setup(cx);
        fill(&v, cx);
        submit(&v, cx);
        v.update(cx, |v, cx| {
            v.errors = FormErrors::default();
            cx.notify();
        });
        draw(cx);
        let f = cx.update(|_, cx| v.read(cx).second_focus.clone());
        focus(f, cx);
        v.update(cx, |v, cx| {
            v.errors = FormErrors::new(vec![FormError::new("first", "Already taken")]);
            cx.notify();
        });
        draw(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(v.first_state.as_ref().unwrap().invalid());
            assert!(v.second_focus.is_focused(w));
            assert_eq!(v.submissions.len(), 1);
        });
    }
    #[gpui::test]
    fn pointer_focus_leaving_field_validates_inherited_on_blur_mode(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        v.update(cx, |v, cx| {
            v.mode = FieldValidationMode::OnBlur;
            cx.notify();
        });
        draw(cx);
        let f = cx.update(|_, cx| v.read(cx).first_focus.clone());
        focus(f, cx);
        cx.simulate_input("a");
        draw(cx);
        cx.update(|_, cx| assert!(!v.read(cx).first_state.as_ref().unwrap().invalid()));
        click("ordinary", cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(
                !v.first_focus.is_focused(w),
                "Pointer click must transfer focus to the button"
            );
            assert!(
                v.first_state.as_ref().unwrap().invalid(),
                "Leaving the field must validate its accepted value"
            );
        });
    }
}
