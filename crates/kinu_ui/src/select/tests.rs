use super::*;
use crate::select::parts::ItemTextContext;
use crate::{
    Button, Field, FieldActions, FieldError, FieldErrorMatch, FieldLabel, FieldValidationMode,
    select::{SelectGroup, SelectGroupLabel, SelectItemText, SelectSeparator, SelectValue},
};
use gpui::AnyElement;
use gpui::AppContext as _;
use gpui::private::serde::Deserialize;
use gpui::{
    Bounds, Context, Element, GlobalElementId, InspectorElementId, KeyDownEvent, KeyUpEvent,
    Keystroke, LayoutId, Modifiers, Render, TestAppContext, VisualTestContext, px,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

gpui::actions!(select_fixture, [FocusNext, FocusPrevious]);

#[derive(Clone, Copy)]
enum ProbedPart {
    Value,
    ItemText,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TextPair {
    value: Bounds<Pixels>,
    target: Bounds<Pixels>,
}

struct InitialPairCapture {
    child: AnyElement,
    value: Rc<TextMeasurement>,
    target: Rc<TextMeasurement>,
    first: Rc<Cell<Option<TextPair>>>,
}
impl IntoElement for InitialPairCapture {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for InitialPairCapture {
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
        (self.child.request_layout(window, cx), ())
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
        self.child.prepaint(window, cx);
        if self.first.get().is_none() {
            self.first.set(Some(TextPair {
                value: self
                    .value
                    .window_bounds
                    .get()
                    .expect("trigger text must be measured before the popup's first prepaint"),
                target: self
                    .target
                    .window_bounds
                    .get()
                    .expect("option text must be measured by its real child prepaint"),
            }));
        }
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

#[derive(IntoElement)]
struct PartProbe {
    value_probe: Option<Entity<ValueCacheProbe>>,
    value_probe_placement: StateProbePlacement,
    typed_values: Option<Rc<RefCell<Vec<Selection<u8>>>>>,
    part: ProbedPart,
    empty_item_text: bool,
    measurements: Rc<RefCell<BTreeMap<String, Rc<TextMeasurement>>>>,
    first_pair: Rc<Cell<Option<TextPair>>>,
    displayed_labels: Rc<RefCell<Vec<SharedString>>>,
    capture_label: SharedString,
}
impl RenderOnce for PartProbe {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let context = match self.part {
            ProbedPart::Value => window
                .element_context::<TextContext>()
                .expect("real select value scope"),
            ProbedPart::ItemText => {
                &window
                    .element_context::<ItemTextContext>()
                    .expect("real select item scope")
                    .0
            }
        };
        let key = match self.part {
            ProbedPart::Value => "value".to_owned(),
            ProbedPart::ItemText => format!(
                "item:{}",
                context.text.as_deref().expect("registered option label")
            ),
        };
        self.measurements
            .borrow_mut()
            .insert(key, context.measurement.clone());
        match self.part {
            ProbedPart::Value => {
                *self.displayed_labels.borrow_mut() = context.labels.to_vec();
                let mut value = SelectValue::new("Select fruit");
                if let Some(probe) = self.value_probe {
                    let placement = self.value_probe_placement;
                    value = value.render_value::<u8, _>(move |_| match placement {
                        StateProbePlacement::Inline => probe
                            .cached(StyleRefinement::default().w(px(64.)).h(px(38.)))
                            .into_any_element(),
                        StateProbePlacement::Deferred => gpui::deferred(
                            probe.cached(StyleRefinement::default().w(px(64.)).h(px(38.))),
                        )
                        .into_any_element(),
                    });
                } else if let Some(observed) = self.typed_values {
                    value = value.render_value::<u8, _>(move |selected| {
                        observed.borrow_mut().push(selected.clone());
                        div()
                            .w(px(64.))
                            .h(px(38.))
                            .debug_selector(|| "typed-value-content".into())
                    });
                }
                value.into_any_element()
            }
            ProbedPart::ItemText => {
                let mut child = SelectItemText::new();
                if self.empty_item_text {
                    child = child.children(Vec::<AnyElement>::new());
                }
                let child = child.into_any_element();
                if context.text.as_deref() == Some(self.capture_label.as_ref()) {
                    let value = self
                        .measurements
                        .borrow()
                        .get("value")
                        .expect("trigger value requested layout first")
                        .clone();
                    InitialPairCapture {
                        child,
                        value,
                        target: context.measurement.clone(),
                        first: self.first_pair,
                    }
                    .into_any_element()
                } else {
                    child
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum StateProbePlacement {
    Inline,
    Deferred,
}

struct ItemStateProbe {
    state: Option<crate::SelectItemState>,
    prepainted: Rc<Cell<Option<crate::SelectItemState>>>,
    painted: Rc<Cell<Option<crate::SelectItemState>>>,
    renders: usize,
    retained: u32,
}
impl Render for ItemStateProbe {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.state = Some(
            *window
                .element_context::<crate::SelectItemState>()
                .expect("cached item state"),
        );
        self.renders += 1;
        let prepainted = self.prepainted.clone();
        let painted = self.painted.clone();
        gpui::canvas(
            move |_, window, _| {
                prepainted.set(Some(
                    *window
                        .element_context::<crate::SelectItemState>()
                        .expect("prepaint item state"),
                ))
            },
            move |_, _, window, _| {
                painted.set(Some(
                    *window
                        .element_context::<crate::SelectItemState>()
                        .expect("paint item state"),
                ))
            },
        )
        .size(px(1.))
    }
}

#[derive(Clone, Copy)]
enum DecorationPlacement {
    Inline,
    Cached,
    Deferred,
}
struct DecorationLifetime {
    initializations: Cell<usize>,
    identity: Cell<Option<gpui::EntityId>>,
    alive: RefCell<Option<gpui::WeakEntity<()>>>,
}
struct DecorationProbe {
    lifetime: Option<Rc<DecorationLifetime>>,
    selector: &'static str,
    label: &'static str,
    phases: Rc<Cell<[usize; 3]>>,
}
impl Render for DecorationProbe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(observed) = &self.lifetime {
            let state = window.use_keyed_state("indicator-child-state", cx, |_, _| {
                observed
                    .initializations
                    .set(observed.initializations.get() + 1);
            });
            observed.identity.set(Some(state.entity_id()));
            *observed.alive.borrow_mut() = Some(state.downgrade());
        }
        let mut counts = self.phases.get();
        counts[0] += 1;
        self.phases.set(counts);
        let before = self.phases.clone();
        let after = self.phases.clone();
        let selector = self.selector;
        div()
            .size(px(16.))
            .debug_selector(move || selector.into())
            .child(gpui::Text::new(self.selector.into(), self.label.into()))
            .child(
                gpui::canvas(
                    move |_, _, _| {
                        let mut counts = before.get();
                        counts[1] += 1;
                        before.set(counts);
                    },
                    move |_, _, _, _| {
                        let mut counts = after.get();
                        counts[2] += 1;
                        after.set(counts);
                    },
                )
                .size(px(1.)),
            )
    }
}
struct DecorationSetup {
    keep_mounted: bool,
    icon: Entity<DecorationProbe>,
    indicator: Entity<DecorationProbe>,
    placement: DecorationPlacement,
}
impl DecorationSetup {
    fn content(&self, entity: Entity<DecorationProbe>) -> AnyElement {
        match self.placement {
            DecorationPlacement::Inline => entity.into_any_element(),
            DecorationPlacement::Cached => entity
                .cached(StyleRefinement::default().size(px(16.)))
                .into_any_element(),
            DecorationPlacement::Deferred => {
                gpui::deferred(entity.cached(StyleRefinement::default().size(px(16.))))
                    .into_any_element()
            }
        }
    }
}

#[derive(Clone, Copy)]
enum GroupCaptionContent {
    Default,
    Rich,
    Empty,
    Removed,
}

#[derive(IntoElement)]
struct DecorativeRowProbe {
    index: u8,
    captured: Rc<RefCell<BTreeMap<u8, (SelectIconPresentation, gpui::Hsla)>>>,
}
impl RenderOnce for DecorativeRowProbe {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let facts = window
            .element_context::<SelectIconPresentation>()
            .expect("native row icon facts")
            .clone();
        self.captured
            .borrow_mut()
            .insert(self.index, (facts, window.text_style().color));
        gpui::Empty
    }
}

struct Harness {
    ime_labels: Option<[SharedString; 4]>,
    group_caption: GroupCaptionContent,
    group_caption_text: SharedString,
    decorations: Option<DecorationSetup>,
    value_probe: Option<Entity<ValueCacheProbe>>,
    value_probe_placement: StateProbePlacement,
    typed_values: Option<Rc<RefCell<Vec<Selection<u8>>>>>,
    selected: Selection<u8>,
    open: bool,
    trigger_disabled: bool,
    disabled: bool,
    read_only: bool,
    highlight_on_hover: bool,
    empty_item_text: bool,
    reject_open: bool,
    reject_value: bool,
    open_requests: Vec<(bool, SelectOpenChangeReason)>,
    value_requests: Vec<(Selection<u8>, SelectValueChangeReason)>,
    field: bool,
    invalid: bool,
    validation: FieldValidationMode,
    actions: FieldActions,
    validation_calls: Rc<Cell<usize>>,
    popup_actions: PopupActions,
    exit: PopupExit,
    modality: PopupModality,
    align_with_trigger: bool,
    before_clicks: usize,
    after_clicks: usize,
    measurements: Rc<RefCell<BTreeMap<String, Rc<TextMeasurement>>>>,
    first_pair: Rc<Cell<Option<TextPair>>>,
    displayed_labels: Rc<RefCell<Vec<SharedString>>>,
    grouped: bool,
    observed_item_states: Rc<RefCell<BTreeMap<u8, crate::SelectItemState>>>,
    state_probe: Option<Entity<ItemStateProbe>>,
    probe_placement: StateProbePlacement,
    option_count: usize,
    list_max_height: Option<Pixels>,
    list_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    first_list_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    trigger_width: Pixels,
    min_anchor_width: Option<Pixels>,
    scroll_arrows: bool,
    capture_label: SharedString,
    top_padding: Pixels,
    left_padding: Pixels,
    scale: f32,
    ancestor_scroll: Option<gpui::ScrollHandle>,
    after_focus: Option<FocusHandle>,
    focus_on_change: Option<FocusHandle>,
    field_focused: bool,
    tab_actions: Rc<Cell<usize>>,
    presentation_samples: Rc<RefCell<Vec<SelectListPresentation>>>,
    acknowledgement_delay: Duration,
    popup_motion: Option<(PopupMotion, PopupMotionAxes)>,
    viewport_wraps: Rc<Cell<usize>>,
    viewport_decorator:
        Option<Rc<dyn Fn(ScrollViewportPresentation) -> ScrollViewportPresentation>>,
    decorative_parts: Option<SelectPartsPresentation>,
    decorative_rows: Rc<RefCell<BTreeMap<u8, (SelectIconPresentation, gpui::Hsla)>>>,
}

impl Harness {
    fn new() -> Self {
        Self {
            ime_labels: None,
            group_caption: GroupCaptionContent::Default,
            group_caption_text: "Favourites".into(),
            decorations: None,
            value_probe: None,
            value_probe_placement: StateProbePlacement::Inline,
            typed_values: None,
            selected: Selection::Single(None),
            open: false,
            trigger_disabled: false,
            disabled: false,
            read_only: false,
            highlight_on_hover: true,
            empty_item_text: false,
            reject_open: false,
            reject_value: false,
            open_requests: Vec::new(),
            value_requests: Vec::new(),
            field: false,
            invalid: false,
            validation: FieldValidationMode::OnSubmit,
            actions: FieldActions::new(),
            validation_calls: Rc::new(Cell::new(0)),
            popup_actions: PopupActions::new(),
            exit: PopupExit::Immediate,
            modality: PopupModality::Modal,
            align_with_trigger: true,
            before_clicks: 0,
            after_clicks: 0,
            measurements: Rc::new(RefCell::new(BTreeMap::new())),
            first_pair: Rc::new(Cell::new(None)),
            displayed_labels: Rc::new(RefCell::new(Vec::new())),
            grouped: false,
            observed_item_states: Rc::new(RefCell::new(BTreeMap::new())),
            state_probe: None,
            probe_placement: StateProbePlacement::Inline,
            option_count: 4,
            list_max_height: None,
            list_bounds: Rc::new(Cell::new(None)),
            first_list_bounds: Rc::new(Cell::new(None)),
            trigger_width: px(160.),
            min_anchor_width: None,
            scroll_arrows: false,
            capture_label: "Fuji".into(),
            top_padding: px(12.),
            left_padding: px(12.),
            scale: 1.,
            ancestor_scroll: None,
            after_focus: None,
            focus_on_change: None,
            field_focused: false,
            tab_actions: Rc::new(Cell::new(0)),
            presentation_samples: Rc::new(RefCell::new(Vec::new())),
            acknowledgement_delay: Duration::ZERO,
            popup_motion: None,
            viewport_wraps: Rc::new(Cell::new(0)),
            viewport_decorator: None,
            decorative_parts: None,
            decorative_rows: Rc::new(RefCell::new(BTreeMap::new())),
        }
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let after_focus = self
            .after_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        let tab_actions = self.tab_actions.clone();
        let before = Button::new("before")
            .w(px(160.))
            .h(px(24.))
            .child("Before")
            .on_click(cx.listener(|this, _, _, cx| {
                this.before_clicks += 1;
                cx.notify();
            }));
        let mut after = Button::new("after")
            .w(px(160.))
            .h(px(24.))
            .child("After")
            .on_click(cx.listener(|this, _, _, cx| {
                this.after_clicks += 1;
                cx.notify();
            }))
            .child(div().debug_selector(|| "after-content".into()).size(px(1.)));
        after.control = after.control.track_focus(&after_focus);
        let mut trigger = SelectTrigger::new("trigger")
            .disabled(self.trigger_disabled)
            .w(self.trigger_width)
            .h(px(32.))
            .child(PartProbe {
                part: ProbedPart::Value,
                empty_item_text: false,
                value_probe: self.value_probe.clone(),
                value_probe_placement: self.value_probe_placement,
                typed_values: self.typed_values.clone(),
                measurements: self.measurements.clone(),
                first_pair: self.first_pair.clone(),
                displayed_labels: self.displayed_labels.clone(),
                capture_label: self.capture_label.clone(),
            });
        if let Some(decorations) = &self.decorations {
            trigger = trigger.child(
                crate::SelectIcon::new()
                    .absolute()
                    .right(px(0.))
                    .top(px(0.))
                    .size(px(16.))
                    .child(decorations.content(decorations.icon.clone())),
            );
        }
        trigger.control.element = trigger
            .control
            .element
            .debug_selector(|| "select-trigger".into());
        let mut popup = SelectPopup::new("popup").w(px(160.));
        if let Some(offset) = self.min_anchor_width {
            popup = popup.min_anchor_width(offset);
        }
        let mut select = Select::new("fruit", self.selected.clone(), self.open)
            .disabled(self.disabled)
            .read_only(self.read_only)
            .highlight_item_on_hover(self.highlight_on_hover)
            .accessibility_label("Fruit")
            .exit(self.exit)
            .actions(&self.popup_actions)
            .modality(self.modality)
            .trigger(trigger)
            .positioner(
                SelectPositioner::new()
                    .align_item_with_trigger(self.align_with_trigger)
                    .align(crate::PopupAlign::Start)
                    .side_offset(px(4.)),
            )
            .popup(popup);
        if let Some((motion, axes)) = &self.popup_motion {
            select = select.motion(motion.clone()).motion_axes(*axes);
        }
        if let Some(parts) = &self.decorative_parts {
            select = select.parts_presentation(parts.clone());
        }
        if let Some(decorate) = &self.viewport_decorator {
            let decorate = decorate.clone();
            select = select.viewport_presentation(move |native, _, _| decorate(native));
        }
        let mut list = SelectList::new("list");
        if let Some(height) = self.list_max_height {
            list = list.max_h(height);
        }
        let list_bounds = self.list_bounds.clone();
        let first_list_bounds = self.first_list_bounds.clone();
        list.element = list.element.on_prepainted(move |bounds, window, _| {
            let bounds = window.element_to_window(bounds);
            list_bounds.set(Some(bounds));
            if first_list_bounds.get().is_none() {
                first_list_bounds.set(Some(bounds));
            }
        });
        if self.scroll_arrows {
            list = list.scroll_padding(gpui::Edges {
                top: px(16.),
                bottom: px(16.),
                left: px(0.),
                right: px(0.),
            });
        }
        list.element = list
            .element
            .debug_selector(|| "select-list-viewport".into());
        select = select.list(list);
        if self.scroll_arrows {
            let mut up = crate::SelectScrollUpArrow::new("up").h(px(16.)).child("Up");
            up.element = up.element.debug_selector(|| "scroll-up".into());
            let mut down = crate::SelectScrollDownArrow::new("down")
                .h(px(16.))
                .child("Down");
            down.element = down.element.debug_selector(|| "scroll-down".into());
            select = select.scroll_up_arrow(up).scroll_down_arrow(down);
        }
        // The public callback has separate typed arguments; bind the entity weakly.
        let samples = self.presentation_samples.clone();
        let wraps = self.viewport_wraps.clone();
        select = select
            .selection_acknowledgement(self.acknowledgement_delay)
            .list_layers(SelectListLayers::new().behind(move |facts, _, _| {
                samples.borrow_mut().push(facts.clone());
                div().into_any_element()
            }))
            .viewport_slot(move |native, _, _, _| {
                wraps.set(wraps.get() + 1);
                native
            });
        let weak = cx.weak_entity();
        select = select.on_open_change(move |open, reason, _, cx| {
            weak.update(cx, |this, cx| {
                this.open_requests.push((open, reason));
                if !this.reject_open {
                    this.open = open;
                }
                cx.notify();
            })
            .expect("test view remains mounted");
        });
        let weak = cx.weak_entity();
        select = select.on_value_change(move |value, reason, window, cx| {
            let focus = weak
                .update(cx, |this, cx| {
                    this.value_requests.push((value.clone(), reason));
                    if !this.reject_value {
                        this.selected = value.clone();
                    }
                    cx.notify();
                    this.focus_on_change.clone()
                })
                .expect("test view remains mounted");
            if let Some(focus) = focus {
                focus.focus(window, cx);
            }
        });
        let mut options = Vec::new();
        for index in 0..self.option_count {
            let label: SharedString = if let Some(labels) = &self.ime_labels {
                labels[index].clone()
            } else {
                match index {
                    0 => "Gala".into(),
                    1 => "Granny Smith".into(),
                    2 => "Fuji".into(),
                    3 => "Golden Delicious".into(),
                    _ => format!("Option {index}").into(),
                }
            };
            let observed = self.observed_item_states.clone();
            let measurements = self.measurements.clone();
            let first_pair = self.first_pair.clone();
            let displayed_labels = self.displayed_labels.clone();
            let capture_label = self.capture_label.clone();
            let empty_item_text = self.empty_item_text;
            let mut item = SelectItem::new(("option", index), index as u8, label)
                .disabled(index == 1)
                .h(px(32.))
                .child_with_state(move |item_state| {
                    observed.borrow_mut().insert(index as u8, item_state);
                    PartProbe {
                        part: ProbedPart::ItemText,
                        empty_item_text,
                        value_probe: None,
                        value_probe_placement: StateProbePlacement::Inline,
                        typed_values: None,
                        measurements,
                        first_pair,
                        displayed_labels,
                        capture_label,
                    }
                });
            if self.decorative_parts.is_some() {
                item = item.child(DecorativeRowProbe {
                    index: index as u8,
                    captured: self.decorative_rows.clone(),
                });
            }
            if index == 2
                && let Some(probe) = &self.state_probe
            {
                let probe = probe.clone();
                let placement = self.probe_placement;
                item = item.child_with_state(move |_| match placement {
                    StateProbePlacement::Inline => {
                        probe.cached(StyleRefinement::default()).into_any_element()
                    }
                    StateProbePlacement::Deferred => {
                        gpui::deferred(probe.cached(StyleRefinement::default())).into_any_element()
                    }
                });
            }
            if index == 2
                && let Some(decorations) = &self.decorations
            {
                item = item.child(
                    crate::SelectItemIndicator::new()
                        .keep_mounted(decorations.keep_mounted)
                        .absolute()
                        .right(px(0.))
                        .top(px(0.))
                        .size(px(16.))
                        .child(decorations.content(decorations.indicator.clone())),
                );
            }
            item.control.element = item
                .control
                .element
                .debug_selector(move || format!("option-{index}").into());
            options.push(item);
        }
        if self.grouped {
            let mut options = options.into_iter();
            let first = options.next().expect("fixture Gala");
            let mut favourites = SelectGroup::new("favourites")
                .item(options.next().expect("fixture Granny Smith"))
                .item(options.next().expect("fixture Fuji"));
            if !matches!(self.group_caption, GroupCaptionContent::Removed) {
                let mut label = SelectGroupLabel::new(self.group_caption_text.clone()).h(px(24.));
                label.element = label.element.debug_selector(|| "group-caption".into());
                label = match self.group_caption {
                    GroupCaptionContent::Default | GroupCaptionContent::Removed => label,
                    GroupCaptionContent::Rich => label.child(
                        div()
                            .w(px(37.))
                            .h(px(19.))
                            .debug_selector(|| "rich-group-caption".into())
                            .child(gpui::Text::new(
                                "rich-caption-text".into(),
                                "Visual caption only".into(),
                            )),
                    ),
                    GroupCaptionContent::Empty => label.children(Vec::<AnyElement>::new()),
                };
                favourites = favourites.label(label);
            }
            select = select
                .item(first)
                .group(favourites)
                .separator(SelectSeparator::new("fruit-separator").h(px(1.)));
            let mut other =
                SelectGroup::new("other").label(SelectGroupLabel::new("Other fruit").h(px(24.)));
            for item in options {
                other = other.item(item);
            }
            select = select.group(other);
        } else {
            for item in options {
                select = select.item(item);
            }
        }
        let root = div()
            .id("host")
            .debug_selector(|| "select-host".into())
            .key_context("SelectFixture")
            .on_action(move |_: &FocusNext, window, cx| {
                tab_actions.set(tab_actions.get() + 1);
                window.focus_next(cx);
            })
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .flex()
            .flex_col()
            .gap(px(16.))
            .p(px(12.))
            .pt(self.top_padding)
            .pl(self.left_padding)
            .w(px(320.))
            .scale(self.scale)
            .child(before);
        let root = if self.field {
            let actions = self.actions.clone();
            let validation_calls = self.validation_calls.clone();
            root.child(
                Field::new("fruit-field", select)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .actions(&actions)
                    .required("Choose fruit")
                    .validation_mode(self.validation)
                    .validate(move |_| {
                        validation_calls.set(validation_calls.get() + 1);
                        Vec::new()
                    })
                    .label(FieldLabel::new("Fruit label").h(px(20.)))
                    .error(FieldError::new(FieldErrorMatch::ValueMissing))
                    .on_state_change(cx.listener(|this, state: &crate::FieldState, _, cx| {
                        this.invalid = state.invalid();
                        this.field_focused = state.focused;
                        cx.notify();
                    })),
            )
        } else {
            root.child(select)
        };
        let content = root.child(after);
        if let Some(handle) = &self.ancestor_scroll {
            div()
                .id("scrolling-parent")
                .flex()
                .flex_col()
                .w(px(320.))
                .h(px(240.))
                .overflow_y_scroll()
                .track_scroll(handle)
                .child(content.flex_none())
                .child(div().flex_none().h(px(600.)))
                .into_any_element()
        } else {
            content.into_any_element()
        }
    }
}

fn bind_fixture_tab_keys(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([
            gpui::KeyBinding::new("tab", FocusNext, Some("SelectFixture")),
            gpui::KeyBinding::new("shift-tab", FocusPrevious, Some("SelectFixture")),
        ])
    });
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
}

fn key(cx: &mut VisualTestContext, key: &str) {
    dispatch_key(cx, key);
    draw(cx);
}

fn dispatch_key(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).expect("valid test keystroke");
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
}

fn focus_trigger(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.focus_next(cx);
        window.focus_next(cx);
    });
    draw(cx);
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let position = cx
        .debug_bounds(selector)
        .expect("test control has bounds")
        .center();
    cx.simulate_click(position, Modifiers::default());
    draw(cx);
}

fn click_field_label(cx: &mut VisualTestContext) {
    let trigger = cx
        .debug_bounds("select-trigger")
        .expect("field control is laid out");
    // The fixture declares a 20px label and a 4px gap before its control.
    let position = gpui::point(trigger.left() + px(12.), trigger.top() - px(14.));
    cx.simulate_click(position, Modifiers::default());
    draw(cx);
}

#[gpui::test]
fn vertical_popup_motion_preserves_width_and_keyboard_selection(cx: &mut TestAppContext) {
    let animation = gpui::Animation::new(Duration::from_secs(60)).with_easing(|_| 0.);
    let motion = PopupMotion {
        enter: animation.clone(),
        exit: animation,
        initial_opacity: 1.,
        initial_scale: 0.5,
        enter_offset: px(0.),
        exit_offset: px(0.),
        origin: crate::PopupTransformOrigin::Aligned,
    };
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.open = true;
        view.align_with_trigger = false;
        view.popup_motion = Some((motion, PopupMotionAxes::Both));
        view
    });
    draw(cx);
    let uniform = view.read_with(cx, |view, _| view.list_bounds.get().unwrap());
    view.update(cx, |view, cx| {
        view.popup_motion.as_mut().unwrap().1 = PopupMotionAxes::Vertical;
        cx.notify();
    });
    draw(cx);
    let vertical = view.read_with(cx, |view, _| view.list_bounds.get().unwrap());
    assert_eq!(vertical.size.width, uniform.size.width * 2.);
    assert_eq!(vertical.size.height, uniform.size.height);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    draw(cx);
    let reduced = view.read_with(cx, |view, _| view.list_bounds.get().unwrap());
    assert_eq!(reduced.size.width, vertical.size.width);
    assert_eq!(reduced.size.height, vertical.size.height * 2.);
    key(cx, "end");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.selected.clone()), Selection::Single(Some(3)));
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn stateful_item_children_follow_keyboard_selection_and_final_disabled_state(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Single(Some(2));
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    let observed = view.read_with(cx, |view, _| view.observed_item_states.borrow().clone());
    assert_eq!(
        observed[&2],
        crate::SelectItemState {
            selected: true,
            highlighted: true,
            disabled: false
        }
    );
    assert!(observed[&1].disabled);
    key(cx, "down");
    let observed = view.read_with(cx, |view, _| view.observed_item_states.borrow().clone());
    assert_eq!(
        observed[&2],
        crate::SelectItemState {
            selected: true,
            highlighted: false,
            disabled: false
        }
    );
    assert_eq!(
        observed[&3],
        crate::SelectItemState {
            selected: false,
            highlighted: true,
            disabled: false
        }
    );
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    draw(cx);
    assert!(view.read_with(cx, |view, _| {
        view.observed_item_states
            .borrow()
            .values()
            .all(|state| state.disabled)
    }));
    view.update(cx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    draw(cx);
    let observed = view.read_with(cx, |view, _| view.observed_item_states.borrow().clone());
    assert!(!observed[&0].disabled);
    assert!(observed[&1].disabled);
    assert!(!observed[&3].disabled);
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(3))
    );
}

#[gpui::test]
fn cached_and_deferred_item_content_refreshes_without_replacing_its_view(cx: &mut TestAppContext) {
    for placement in [StateProbePlacement::Inline, StateProbePlacement::Deferred] {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Harness::new();
            view.selected = Selection::Single(Some(2));
            view.align_with_trigger = false;
            view.probe_placement = placement;
            view.state_probe = Some(cx.new(|_| ItemStateProbe {
                state: None,
                prepainted: Rc::new(Cell::new(None)),
                painted: Rc::new(Cell::new(None)),
                renders: 0,
                retained: 23,
            }));
            view
        });
        draw(cx);
        focus_trigger(cx);
        key(cx, "down");
        let probe = view.read_with(cx, |view, _| view.state_probe.clone().unwrap());
        let first = crate::SelectItemState {
            selected: true,
            highlighted: true,
            disabled: false,
        };
        probe.read_with(cx, |probe, _| {
            assert_eq!(probe.state, Some(first));
            assert_eq!(probe.prepainted.get(), Some(first));
            assert_eq!(probe.painted.get(), Some(first));
        });
        let first_renders = probe.read_with(cx, |probe, _| probe.renders);
        view.update(cx, |_, cx| cx.notify());
        draw(cx);
        assert_eq!(
            probe.read_with(cx, |probe, _| probe.renders),
            first_renders,
            "an unchanged item scope must reuse its cached child"
        );
        key(cx, "down");
        let next = crate::SelectItemState {
            selected: true,
            highlighted: false,
            disabled: false,
        };
        probe.read_with(cx, |probe, _| {
            assert_eq!(probe.state, Some(next));
            assert_eq!(probe.prepainted.get(), Some(next));
            assert_eq!(probe.painted.get(), Some(next));
            assert_eq!(probe.retained, 23);
        });
        view.update(cx, |view, cx| {
            view.selected = Selection::Single(Some(3));
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        let disabled = crate::SelectItemState {
            selected: false,
            highlighted: false,
            disabled: true,
        };
        probe.read_with(cx, |probe, _| {
            assert_eq!(probe.state, Some(disabled));
            assert_eq!(probe.prepainted.get(), Some(disabled));
            assert_eq!(probe.painted.get(), Some(disabled));
            assert_eq!(probe.retained, 23);
        });
    }
}

#[gpui::test]
fn fieldset_disabled_is_visible_to_stateful_item_children(cx: &mut TestAppContext) {
    struct Fixture {
        disabled: bool,
        observed: Rc<Cell<Option<crate::SelectItemState>>>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let observed = self.observed.clone();
            crate::Fieldset::new("ancestor")
                .disabled(self.disabled)
                .child(
                    Select::new("field-option", Selection::Single(Some(1_u8)), true)
                        .trigger(
                            super::super::parts::SelectTrigger::new("trigger")
                                .child(SelectValue::new("Choose")),
                        )
                        .positioner(SelectPositioner::new().align_item_with_trigger(false))
                        .item(
                            SelectItem::new("option", 1, "One").child_with_state(move |state| {
                                observed.set(Some(state));
                                SelectItemText::new()
                            }),
                        ),
                )
        }
    }
    let observed = Rc::new(Cell::new(None));
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        disabled: true,
        observed: observed.clone(),
    });
    for disabled in [true, false, true] {
        view.update(cx, |view, cx| {
            view.disabled = disabled;
            cx.notify();
        });
        draw(cx);
        let state = observed.get().expect("root-derived item state");
        assert_eq!(state.disabled, disabled);
        assert!(state.selected);
    }
}

#[gpui::test]
fn stateful_item_children_append_without_boxes_and_preserve_semantic_labels(
    cx: &mut TestAppContext,
) {
    struct Fixture {
        bounds: Rc<RefCell<[Option<Bounds<Pixels>>; 3]>>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let first = self.bounds.clone();
            let middle = self.bounds.clone();
            let last = self.bounds.clone();
            Select::new("ordered", Selection::Single(Some(1_u8)), true)
                .accessibility_label("Options")
                .trigger(
                    super::super::parts::SelectTrigger::new("trigger")
                        .child(SelectValue::new("Unused").child(div().w(px(64.)).h(px(38.)))),
                )
                .positioner(SelectPositioner::new().align_item_with_trigger(false))
                .popup(SelectPopup::new("popup").w(px(100.)))
                .item(
                    SelectItem::new("option", 1, "Metadata alias")
                        .flex()
                        .child(
                            div()
                                .w(px(4.))
                                .h(px(8.))
                                .on_prepainted(move |bounds, window, _| {
                                    first.borrow_mut()[0] = Some(window.element_to_window(bounds))
                                }),
                        )
                        .child_with_state(move |state| {
                            assert!(state.selected);
                            div()
                                .w(px(7.))
                                .h(px(8.))
                                .on_prepainted(move |bounds, window, _| {
                                    middle.borrow_mut()[1] = Some(window.element_to_window(bounds))
                                })
                        })
                        .child(div().w(px(11.)).h(px(8.)).on_prepainted(
                            move |bounds, window, _| {
                                last.borrow_mut()[2] = Some(window.element_to_window(bounds))
                            },
                        )),
                )
        }
    }
    let bounds = Rc::new(RefCell::new([None; 3]));
    let (_, cx) = cx.add_window_view(|_, _| Fixture {
        bounds: bounds.clone(),
    });
    activate_accessibility(cx);
    let [first, middle, last] =
        (*bounds.borrow()).map(|bounds| bounds.expect("actual child bounds"));
    assert_eq!(first.size.width, px(4.));
    assert_eq!(middle.size.width, px(7.));
    assert_eq!(last.size.width, px(11.));
    assert_eq!(middle.left(), first.right());
    assert_eq!(last.left(), middle.right());
    assert_eq!(middle.top(), first.top());
    let tree = accessibility_tree(cx);
    let trigger = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "ComboBox")
        .unwrap();
    assert_eq!(trigger.aria.value.as_deref(), Some("Metadata alias"));
    let option = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "ListBoxOption")
        .unwrap();
    assert_eq!(option.aria.label.as_deref(), Some("Metadata alias"));
}

#[gpui::test]
fn popup_minimum_width_uses_the_same_frame_anchor_and_local_offset(cx: &mut TestAppContext) {
    for scale in [1., 1.25] {
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut view = Harness::new();
            view.min_anchor_width = Some(px(28.));
            view.scale = scale;
            view.top_padding = px(160.);
            view.left_padding = px(80.);
            view
        });
        draw(cx);
        for width in [px(400.), px(480.)] {
            view.update(cx, |view, cx| {
                view.first_list_bounds.set(None);
                view.trigger_width = width;
                view.open = true;
                cx.notify();
            });
            draw(cx);
            let (anchor, first, current) = view.read_with(cx, |view, _| {
                (
                    view.measurements.borrow()["value"]
                        .window_bounds
                        .get()
                        .unwrap(),
                    view.first_list_bounds.get().unwrap(),
                    view.list_bounds.get().unwrap(),
                )
            });
            assert_eq!(anchor.size.width, width * scale);
            assert_eq!(
                first.size.width,
                anchor.size.width + px(28.) * scale,
                "initial popup frame must use the current measured anchor at scale {scale}"
            );
            assert_eq!(
                current.size.width, first.size.width,
                "later growth constraint passes must preserve the anchor minimum width"
            );
        }
        view.update(cx, |view, cx| {
            view.min_anchor_width = None;
            view.first_list_bounds.set(None);
            cx.notify();
        });
        draw(cx);
        let natural = view
            .read_with(cx, |view, _| view.first_list_bounds.get())
            .unwrap();
        assert_eq!(
            natural.size.width,
            px(160.) * scale,
            "removing the anchor minimum must restore the caller's own width"
        );
    }
}

#[gpui::test]
fn keyboard_open_navigation_and_commit_are_separate(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness::new());
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.value_requests.clone()),
        vec![(
            Selection::Single(Some(2)),
            SelectValueChangeReason::Keyboard
        )]
    );
    key(cx, "space");
    key(cx, "end");
    key(cx, "home");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(0))
    );
}

#[gpui::test]
fn closed_typeahead_commits_but_open_typeahead_only_highlights(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness::new());
    draw(cx);
    focus_trigger(cx);
    key(cx, "f");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    assert!(!view.read_with(cx, |view, _| view.open));
    key(cx, "down");
    key(cx, "g");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(3))
    );
}

#[gpui::test]
fn read_only_can_open_and_browse_but_never_commit(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.read_only = true;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "f");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    key(cx, "up");
    key(cx, "home");
    key(cx, "f");
    key(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
    click(cx, "option-2");
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn rejected_open_and_value_requests_do_not_change_controlled_state(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.reject_open = true;
        view.reject_value = true;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert!(cx.debug_bounds("option-0").is_none());
    key(cx, "f");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    view.update(cx, |view, cx| {
        view.reject_open = false;
        cx.notify();
    });
    draw(cx);
    key(cx, "down");
    key(cx, "end");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn pointer_skips_disabled_options_and_selection_closes_the_popup(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness::new());
    draw(cx);
    click(cx, "select-trigger");
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None),
        "the release that opened an aligned popup must not select its overlaid option"
    );
    click(cx, "option-1");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    assert!(view.read_with(cx, |view, _| view.open));
    click(cx, "option-2");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.value_requests[0].1),
        SelectValueChangeReason::Pointer
    );
}

#[gpui::test]
fn disabled_control_cannot_open_or_commit_even_when_forced_open(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.disabled = true;
        view
    });
    draw(cx);
    click(cx, "select-trigger");
    assert!(view.read_with(cx, |view, _| view.open_requests.is_empty()));
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "option-2");
    key(cx, "end");
    key(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
}

#[gpui::test]
fn field_label_focuses_without_opening_and_required_validation_clears_on_selection(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.field = true;
        view.validation = FieldValidationMode::OnBlur;
        view
    });
    draw(cx);
    let actions = view.read_with(cx, |view, _| view.actions.clone());
    cx.update(|window, _| actions.validate(window));
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.invalid));
    click_field_label(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    key(cx, "down");
    key(cx, "f");
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    assert!(!view.read_with(cx, |view, _| view.invalid));
}

#[derive(Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct AccessibilityTree {
    nodes: BTreeMap<String, AccessibilityNode>,
}
#[derive(Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct AccessibilityNode {
    accesskit_id: String,
    aria: Semantics,
}
#[derive(Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct Semantics {
    role: String,
    label: Option<String>,
    expanded: Option<bool>,
    selected: Option<bool>,
    value: Option<String>,
    multiselectable: Option<bool>,
    #[serde(default)]
    controls: Vec<String>,
    #[serde(default)]
    labelled_by: Vec<String>,
}

fn accessibility_tree(cx: &mut VisualTestContext) -> AccessibilityTree {
    let json = cx.update(|window, _| {
        window
            .debug_a11y_tree_json()
            .expect("test accessibility is active")
    });
    gpui::private::serde_json::from_str(&json).expect("valid accessibility tree")
}

fn activate_accessibility(cx: &mut VisualTestContext) {
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("test platform supports accessibility activation")
    });
    cx.run_until_parked();
    draw(cx);
}

fn accessible_click(cx: &mut VisualTestContext, node: &AccessibilityNode) {
    let target_node = gpui::accesskit::NodeId(node.accesskit_id.parse().expect("native node id"));
    cx.update(|window, cx| {
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: AccessibleAction::Click,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node,
                data: None,
            },
            cx,
        )
    });
    draw(cx);
}

#[gpui::test]
fn accessible_activation_and_controls_resolve_to_the_live_listbox(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness::new());
    activate_accessibility(cx);
    draw(cx);
    let closed = accessibility_tree(cx);
    let trigger = closed
        .nodes
        .values()
        .find(|node| node.aria.role == "ComboBox")
        .expect("combobox semantic node");
    assert_eq!(trigger.aria.expanded, Some(false));
    assert!(
        trigger.aria.controls.is_empty(),
        "unmounted listbox cannot be an accessibility target"
    );
    accessible_click(cx, trigger);
    assert!(view.read_with(cx, |view, _| view.open));
    let opened = accessibility_tree(cx);
    let trigger = opened
        .nodes
        .values()
        .find(|node| node.aria.role == "ComboBox")
        .unwrap();
    let listbox = opened
        .nodes
        .values()
        .find(|node| node.aria.role == "ListBox")
        .expect("live listbox semantic node");
    assert_eq!(trigger.aria.controls, vec![listbox.accesskit_id.clone()]);
    assert_eq!(trigger.aria.expanded, Some(true));
    let option = opened
        .nodes
        .values()
        .find(|node| {
            node.aria.role == "ListBoxOption" && node.aria.label.as_deref() == Some("Fuji")
        })
        .expect("named native option");
    assert_eq!(option.aria.selected, Some(false));
    accessible_click(cx, option);
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.value_requests[0].1),
        SelectValueChangeReason::Accessibility
    );
}

#[gpui::test]
fn modal_trigger_can_close_and_outside_press_does_not_activate_background(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    click(cx, "select-trigger");
    assert!(view.read_with(cx, |view, _| view.open));
    click(cx, "select-trigger");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.open_requests.last().copied()),
        Some((
            false,
            SelectOpenChangeReason::Dismiss(PopupDismissReason::TriggerPress)
        ))
    );
    click(cx, "select-trigger");
    // The before control is above the popup regardless of its alignment.
    cx.simulate_click(gpui::point(px(30.), px(20.)), Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.before_clicks), 0);
}

#[gpui::test]
fn non_modal_outside_press_can_activate_the_background(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.modality = PopupModality::NonModal;
        view
    });
    draw(cx);
    click(cx, "select-trigger");
    cx.simulate_click(gpui::point(px(30.), px(20.)), Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.before_clicks), 1);
}

#[gpui::test]
fn tab_exits_forward_and_backward_without_committing(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness::new());
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "tab");
    assert!(!view.read_with(cx, |view, _| view.open));
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.after_clicks), 1);
    cx.update(|window, cx| window.focus_prev(cx));
    draw(cx);
    key(cx, "down");
    key(cx, "shift-tab");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.before_clicks), 1);
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
}

#[gpui::test]
fn disabling_an_open_control_suppresses_all_commits(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness::new());
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "end");
    key(cx, "enter");
    click(cx, "option-2");
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.open_requests.last().copied()),
        Some((
            false,
            SelectOpenChangeReason::Dismiss(PopupDismissReason::EscapeKey)
        ))
    );
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    cx.simulate_click(gpui::point(px(30.), px(20.)), Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.open_requests.last().copied()),
        Some((
            false,
            SelectOpenChangeReason::Dismiss(PopupDismissReason::OutsidePress)
        ))
    );
}

#[gpui::test]
fn moving_focus_between_trigger_and_options_does_not_validate_the_field(cx: &mut TestAppContext) {
    bind_fixture_tab_keys(cx);
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.field = true;
        view.selected = Selection::Single(Some(2));
        view.validation = FieldValidationMode::OnBlur;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let calls = view.read_with(cx, |view, _| view.validation_calls.clone());
    assert_eq!(
        calls.get(),
        0,
        "initial render must not validate an OnBlur field"
    );
    click_field_label(cx);
    assert_eq!(calls.get(), 0, "label focus must stay within the field");
    key(cx, "down");
    assert_eq!(
        calls.get(),
        0,
        "opening and initial popup focus must not validate"
    );
    key(cx, "down");
    key(cx, "up");
    assert_eq!(calls.get(), 0, "moving between options must not validate");
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(!view.read_with(cx, |view, _| view.invalid));
    key(cx, "escape");
    assert_eq!(calls.get(), 0, "returning to the trigger must not validate");
    assert!(!view.read_with(cx, |view, _| view.invalid));
    assert!(view.read_with(cx, |view, _| view.field_focused));
    key(cx, "tab");
    let focused = cx.update(|window, cx| window.focused(cx));
    let expected = view.read_with(cx, |view, _| view.after_focus.clone());
    assert_eq!(
        focused, expected,
        "Tab must really move to the external After control"
    );
    assert_eq!(
        calls.get(),
        1,
        "leaving the field by Tab must validate exactly once"
    );
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.after_clicks),
        1,
        "Tab must really focus the external next control"
    );
    assert_eq!(calls.get(), 1);
    assert!(!view.read_with(cx, |view, _| view.field_focused));
    assert_eq!(view.read_with(cx, |view, _| view.tab_actions.get()), 1);
}

#[gpui::test]
fn manual_exit_remains_inert_until_actions_complete_it(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.exit = PopupExit::Manual;
        view
    });
    activate_accessibility(cx);
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert!(cx.debug_bounds("option-0").is_some());
    let tree = accessibility_tree(cx);
    assert!(!tree.nodes.values().any(|node| node.aria.role == "ListBox"));
    let actions = view.read_with(cx, |view, _| view.popup_actions.clone());
    let token = actions
        .exit_token()
        .expect("closing popup issued an exit token");
    cx.update(|window, cx| {
        actions
            .complete_exit(token, window, cx)
            .expect("valid manual completion")
    });
    draw(cx);
    assert!(cx.debug_bounds("option-0").is_none());
}

#[gpui::test]
fn the_first_open_frame_aligns_real_text_and_its_hitbox_at_each_scale(cx: &mut TestAppContext) {
    for scale in [1., 1.25] {
        let (view, cx) = cx.add_window_view(move |_, _| {
            let mut view = Harness::new();
            view.selected = Selection::Single(Some(2));
            view.top_padding = px(160.);
            view.left_padding = px(80.);
            view.scale = scale;
            view
        });
        draw(cx);
        let first_pair = view.read_with(cx, |view, _| view.first_pair.clone());
        assert!(
            first_pair.get().is_none(),
            "closed content must not prepaint an option"
        );
        view.update(cx, |view, cx| {
            view.open = true;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let first = first_pair
            .get()
            .expect("the very first option prepaint must capture its text pair");
        assert!(
            f32::from(first.value.left() - first.target.left()).abs() < 0.01,
            "first-open text left positions differ at scale {scale}: {first:?}"
        );
        assert!(
            f32::from(first.value.center().y - first.target.center().y).abs() < 0.01,
            "first-open text line centers differ at scale {scale}: {first:?}"
        );
        let measurements = view.read_with(cx, |view, _| view.measurements.clone());
        let (value, option) = {
            let measurements = measurements.borrow();
            (
                measurements["value"]
                    .window_bounds
                    .get()
                    .expect("actual trigger value bounds"),
                measurements["item:Fuji"]
                    .window_bounds
                    .get()
                    .expect("actual selected option text bounds"),
            )
        };
        assert!(
            f32::from(value.left() - option.left()).abs() < 0.01,
            "live text left positions differ at scale {scale}: {value:?} / {option:?}"
        );
        assert!(
            f32::from(value.center().y - option.center().y).abs() < 0.01,
            "live text line centers differ at scale {scale}: {value:?} / {option:?}"
        );
        cx.simulate_click(option.center(), Modifiers::default());
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.open));
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(Some(2))
        );
        assert_eq!(
            view.read_with(cx, |view, _| view.open_requests.last().copied()),
            Some((
                false,
                SelectOpenChangeReason::Dismiss(PopupDismissReason::Selection)
            )),
            "the aligned option's visual bounds must hit its option rather than the underlying trigger"
        );
        assert_eq!(
            first_pair.get(),
            Some(first),
            "later frames must not overwrite the first-open measurement"
        );
    }
}

fn wheel(cx: &mut VisualTestContext, position: Point<Pixels>) {
    cx.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-48.))),
        modifiers: Modifiers::default(),
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    });
    draw(cx);
}

#[gpui::test]
fn modal_popup_locks_ancestor_wheel_over_background_and_trigger_until_closed(
    cx: &mut TestAppContext,
) {
    let scroll = gpui::ScrollHandle::new();
    let fixture_scroll = scroll.clone();
    let (view, cx) = cx.add_window_view(move |_, _| {
        let mut view = Harness::new();
        view.align_with_trigger = false;
        view.ancestor_scroll = Some(fixture_scroll);
        view
    });
    draw(cx);
    click(cx, "select-trigger");
    assert!(view.read_with(cx, |view, _| view.open));
    let background = gpui::point(px(300.), px(30.));
    wheel(cx, background);
    assert_eq!(scroll.offset().y, px(0.));
    let trigger = cx.debug_bounds("select-trigger").unwrap().center();
    wheel(cx, trigger);
    assert_eq!(scroll.offset().y, px(0.));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    wheel(cx, background);
    assert!(
        scroll.offset().y < px(0.),
        "the same event must actually scroll the parent after modal close"
    );
}

#[gpui::test]
fn non_modal_popup_allows_ancestor_wheel(cx: &mut TestAppContext) {
    let scroll = gpui::ScrollHandle::new();
    let fixture_scroll = scroll.clone();
    let (view, cx) = cx.add_window_view(move |_, _| {
        let mut view = Harness::new();
        view.align_with_trigger = false;
        view.modality = PopupModality::NonModal;
        view.ancestor_scroll = Some(fixture_scroll);
        view
    });
    draw(cx);
    click(cx, "select-trigger");
    assert!(view.read_with(cx, |view, _| view.open));
    wheel(cx, gpui::point(px(300.), px(30.)));
    assert!(scroll.offset().y < px(0.));
}

#[gpui::test]
fn multiple_selection_toggles_without_closing_and_preserves_both_orders(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Multiple(vec![3, 0]);
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    let labels = view.read_with(cx, |view, _| view.displayed_labels.borrow().clone());
    assert_eq!(
        labels,
        vec![
            SharedString::from("Golden Delicious"),
            SharedString::from("Gala")
        ]
    );
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![3]),
        "the first selected item in rendered order must own initial focus"
    );
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![3, 0]),
        "deselecting must retain the highlighted option, and re-adding appends it"
    );
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![3, 0, 2])
    );
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn single_selected_option_repress_keeps_its_value_and_requests_close(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Single(Some(2));
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.open_requests.last().copied()),
        Some((
            false,
            SelectOpenChangeReason::Dismiss(PopupDismissReason::Selection)
        ))
    );
}

#[gpui::test]
fn multiple_typeahead_is_closed_inactive_and_open_highlight_only(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Multiple(vec![0]);
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "f");
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![0])
    );
    key(cx, "space");
    key(cx, "f");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![0])
    );
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![0, 2])
    );
    assert!(view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn multiple_read_only_and_rejected_values_do_not_change_selection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Multiple(vec![0]);
        view.align_with_trigger = false;
        view.read_only = true;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "f");
    key(cx, "enter");
    click(cx, "option-2");
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
    view.update(cx, |view, cx| {
        view.read_only = false;
        view.reject_value = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "option-2");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![0])
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.value_requests.last().cloned()),
        Some((
            Selection::Multiple(vec![0, 2]),
            SelectValueChangeReason::Pointer
        ))
    );
    assert!(view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn multiple_required_state_follows_empty_and_nonempty_selection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Multiple(vec![]);
        view.field = true;
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    let actions = view.read_with(cx, |view, _| view.actions.clone());
    cx.update(|window, _| actions.validate(window));
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.invalid));
    click_field_label(cx);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![0])
    );
    assert!(!view.read_with(cx, |view, _| view.invalid));
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![])
    );
    assert!(view.read_with(cx, |view, _| view.invalid));
}

#[gpui::test]
fn grouped_options_share_navigation_and_skip_labels_and_separators(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Multiple(vec![3, 0]);
        view.grouped = true;
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "enter");
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![3, 2])
    );
    key(cx, "end");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![2])
    );
    key(cx, "home");
    key(cx, "f");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![]),
        "typeahead must match Fuji rather than a group caption"
    );
    assert!(view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn changing_selection_mode_resets_a_closed_typing_session(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness::new());
    draw(cx);
    focus_trigger(cx);
    key(cx, "g");
    view.update(cx, |view, cx| {
        view.selected = Selection::Multiple(vec![0]);
        cx.notify();
    });
    draw(cx);
    key(cx, "space");
    assert!(
        view.read_with(cx, |view, _| view.open),
        "a stale single typeahead session must not consume the multiple trigger's Space activation"
    );
}

#[gpui::test]
fn grouped_multiple_accessibility_relations_and_actions_are_live(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Multiple(vec![]);
        view.grouped = true;
        view.align_with_trigger = false;
        view
    });
    activate_accessibility(cx);
    click(cx, "select-trigger");
    let tree = accessibility_tree(cx);
    let list = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "ListBox")
        .unwrap();
    assert_eq!(list.aria.multiselectable, Some(true));
    assert!(
        tree.nodes.values().all(|node| !(node.aria.role == "Label"
            && matches!(
                node.aria.value.as_deref(),
                Some("Favourites" | "Other fruit")
            ))),
        "group captions must not appear as independent accessibility labels"
    );
    for label in ["Favourites", "Other fruit"] {
        let group = tree
            .nodes
            .values()
            .find(|node| node.aria.role == "Group" && node.aria.label.as_deref() == Some(label))
            .expect("semantic group name");
        assert!(group.aria.labelled_by.is_empty());
    }
    assert!(tree.nodes.values().any(|node| node.aria.role == "Splitter"));
    let option = tree
        .nodes
        .values()
        .find(|node| {
            node.aria.role == "ListBoxOption" && node.aria.label.as_deref() == Some("Fuji")
        })
        .unwrap();
    accessible_click(cx, option);
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![2])
    );
    assert!(view.read_with(cx, |view, _| view.open));
    let tree = accessibility_tree(cx);
    let option = tree
        .nodes
        .values()
        .find(|node| {
            node.aria.role == "ListBoxOption" && node.aria.label.as_deref() == Some("Fuji")
        })
        .unwrap();
    accessible_click(cx, option);
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![])
    );
    assert!(view.read_with(cx, |view, _| view.open));
}

#[test]
#[should_panic(expected = "duplicate item value")]
fn grouped_options_reject_duplicate_values_across_group_boundaries() {
    let _ = Select::new("duplicate", Selection::<u8>::Multiple(vec![]), false)
        .item(SelectItem::new("first", 1, "First"))
        .group(SelectGroup::new("group").item(SelectItem::new("second", 1, "Second")));
}

#[test]
#[should_panic(expected = "duplicate item id")]
fn grouped_options_reject_duplicate_ids_across_group_boundaries() {
    let _ = Select::new("duplicate", Selection::<u8>::Multiple(vec![]), false)
        .item(SelectItem::new("option", 1, "First"))
        .group(SelectGroup::new("group").item(SelectItem::new("option", 2, "Second")));
}

#[gpui::test]
fn long_list_navigation_and_typeahead_reveal_the_actual_option(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.option_count = 40;
        view.grouped = true;
        view.list_max_height = Some(px(120.));
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "end");
    let viewport = cx
        .debug_bounds("select-list-viewport")
        .expect("list viewport");
    let last = cx.debug_bounds("option-39").expect("last option");
    assert!(
        last.top() >= viewport.top() && last.bottom() <= viewport.bottom(),
        "End must reveal the actual option row: {last:?} in {viewport:?}"
    );
    key(cx, "home");
    let first = cx.debug_bounds("option-0").expect("first option");
    assert!(
        first.top() >= viewport.top() && first.bottom() <= viewport.bottom(),
        "Home must reveal the first row"
    );
    key(cx, "f");
    let matched = cx.debug_bounds("option-2").expect("matched option");
    assert!(matched.top() >= viewport.top() && matched.bottom() <= viewport.bottom());
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
}

#[gpui::test]
fn long_list_first_open_aligns_the_selected_text_after_scrolling_at_each_scale(
    cx: &mut TestAppContext,
) {
    for (scale, top_padding) in [(1., 12.), (1., 160.), (1.25, 160.)] {
        let (view, cx) = cx.add_window_view(move |_, _| {
            let mut view = Harness::new();
            view.option_count = 40;
            view.list_max_height = Some(px(120.));
            view.selected = Selection::Single(Some(38));
            view.capture_label = "Option 38".into();
            view.scale = scale;
            view.left_padding = px(80.);
            view.top_padding = px(top_padding);
            view
        });
        draw(cx);
        let trigger_text = view.read_with(cx, |view, _| {
            view.measurements.borrow()["value"]
                .window_bounds
                .get()
                .expect("trigger text bounds")
        });
        assert!(
            trigger_text.left() >= px(0.) && trigger_text.top() >= px(0.),
            "the alignment fixture must keep its scaled trigger inside the viewport"
        );
        assert!(view.read_with(cx, |view, _| view.first_pair.get().is_none()));
        view.update(cx, |view, cx| {
            view.open = true;
            cx.notify();
        });
        draw(cx);
        let first = view
            .read_with(cx, |view, _| view.first_pair.get())
            .expect("the first popup frame must capture actual text");
        assert_eq!(
            first.value.left(),
            first.target.left(),
            "selected text must align in its first frame at scale {scale}"
        );
        assert_eq!(
            first.value.center().y,
            first.target.center().y,
            "scroll correction must precede the first ItemText prepaint at scale {scale}"
        );
        draw(cx);
        let current = view.read_with(cx, |view, _| {
            let measurements = view.measurements.borrow();
            TextPair {
                value: measurements["value"]
                    .window_bounds
                    .get()
                    .expect("current value text"),
                target: measurements["item:Option 38"]
                    .window_bounds
                    .get()
                    .expect("current selected text"),
            }
        });
        assert_eq!(current.value.left(), current.target.left());
        assert_eq!(
            current.value.center().y,
            current.target.center().y,
            "later frames must preserve the initial constrained height at scale {scale}"
        );
        let viewport = view
            .read_with(cx, |view, _| view.list_bounds.get())
            .expect("actual Window-coordinate list viewport");
        assert!(
            first.target.center().y >= viewport.top()
                && first.target.center().y <= viewport.bottom(),
            "selected text must be inside its live viewport at scale {scale}: first={first:?}, current={current:?}, viewport={viewport:?}"
        );
        cx.simulate_click(current.target.center(), Modifiers::default());
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.open));
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(Some(38))
        );
        assert_eq!(
            view.read_with(cx, |view, _| view.open_requests.last().copied()),
            Some((
                false,
                SelectOpenChangeReason::Dismiss(PopupDismissReason::Selection)
            )),
            "the visible selected text must hit its option rather than the overlapping trigger"
        );
    }
}

#[gpui::test]
fn long_list_arrows_scroll_real_rows_and_stop_after_pointer_exit(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.option_count = 40;
        view.list_max_height = Some(px(120.));
        view.align_with_trigger = false;
        view.scroll_arrows = true;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    assert!(cx.debug_bounds("scroll-up").is_none());
    let down = cx
        .debug_bounds("scroll-down")
        .expect("overflowing list exposes down arrow");
    let before = cx.debug_bounds("option-0").expect("first row");
    cx.simulate_mouse_move(down.center(), None, Modifiers::default());
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(120));
    draw(cx);
    let after = cx
        .debug_bounds("option-0")
        .expect("first row retains measured bounds");
    assert!(
        after.top() < before.top(),
        "arrow hover must move actual list content"
    );
    assert!(cx.debug_bounds("scroll-up").is_some());
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
    cx.simulate_mouse_move(gpui::point(px(300.), px(10.)), None, Modifiers::default());
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(120));
    draw(cx);
    assert_eq!(
        cx.debug_bounds("option-0").unwrap(),
        after,
        "leaving the arrow must cancel its repeat task"
    );
    key(cx, "end");
    assert!(cx.debug_bounds("scroll-down").is_none());
    let up = cx
        .debug_bounds("scroll-up")
        .expect("the bottom edge exposes the up arrow");
    let last_before = cx
        .debug_bounds("option-39")
        .expect("last row at bottom edge");
    cx.simulate_mouse_move(up.center(), None, Modifiers::default());
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(120));
    draw(cx);
    let last_after = cx
        .debug_bounds("option-39")
        .expect("last row after scrolling up");
    assert!(
        last_after.top() > last_before.top(),
        "the up arrow must reveal earlier rows"
    );
    cx.simulate_mouse_move(gpui::point(px(300.), px(10.)), None, Modifiers::default());
    draw(cx);
    key(cx, "home");
    assert!(cx.debug_bounds("scroll-up").is_none());
    assert!(cx.debug_bounds("scroll-down").is_some());
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn pointer_hover_of_a_partly_visible_row_does_not_reveal_it(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.option_count = 40;
        view.list_max_height = Some(px(120.));
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "end");
    let viewport = cx
        .debug_bounds("select-list-viewport")
        .expect("list viewport");
    let partial = cx.debug_bounds("option-36").expect("partly visible option");
    assert!(partial.top() < viewport.top() && partial.bottom() > viewport.top());
    cx.simulate_mouse_move(
        gpui::point(viewport.center().x, viewport.top() + px(2.)),
        None,
        Modifiers::default(),
    );
    draw(cx);
    assert_eq!(
        cx.debug_bounds("option-36").unwrap(),
        partial,
        "pointer focus must not invoke keyboard reveal"
    );
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
}

#[gpui::test]
fn hover_highlight_policy_preserves_keyboard_and_pointer_selection(cx: &mut TestAppContext) {
    for (hover, expected) in [(true, 2), (false, 0)] {
        let (view, cx) = cx.add_window_view(move |_, _| {
            let mut view = Harness::new();
            view.highlight_on_hover = hover;
            view.align_with_trigger = false;
            view
        });
        draw(cx);
        focus_trigger(cx);
        key(cx, "down");
        let fuji = cx.debug_bounds("option-2").expect("Fuji option");
        cx.simulate_mouse_move(fuji.center(), None, Modifiers::default());
        draw(cx);
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(Some(expected))
        );
        key(cx, "down");
        click(cx, "option-3");
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(Some(3)),
            "pointer selection must remain enabled regardless of hover highlight policy"
        );
    }
}

#[gpui::test]
fn hover_highlight_policy_can_change_while_the_popup_is_open(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.highlight_on_hover = false;
        view.align_with_trigger = false;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    let fuji = cx.debug_bounds("option-2").expect("Fuji option");
    cx.simulate_mouse_move(fuji.center(), None, Modifiers::default());
    draw(cx);
    view.update(cx, |view, cx| {
        view.highlight_on_hover = true;
        cx.notify();
    });
    draw(cx);
    let golden = cx
        .debug_bounds("option-3")
        .expect("Golden Delicious option");
    cx.simulate_mouse_move(golden.center(), None, Modifiers::default());
    draw(cx);
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(3))
    );
}

#[gpui::test]
fn aligned_popup_grows_from_wheel_input_then_scrolls_at_its_viewport_cap(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.option_count = 40;
        view.selected = Selection::Single(Some(0));
        view.capture_label = "Gala".into();
        view.top_padding = px(160.);
        view.left_padding = px(80.);
        view
    });
    draw(cx);
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    let first = view
        .read_with(cx, |view, _| view.first_pair.get())
        .expect("initial selected text pair");
    assert_eq!(first.value.left(), first.target.left());
    assert_eq!(
        first.value.center().y,
        first.target.center().y,
        "initial alignment must hold before height growth"
    );
    let initial = view
        .read_with(cx, |view, _| view.list_bounds.get())
        .expect("initial list viewport");
    let cap = cx.update(|window, _| {
        let padding = SelectPositioner::new().options.collision_padding;
        window.fully_visible_bounds().size.height - padding.top - padding.bottom
    });
    assert!(
        initial.size.height < cap,
        "initial first-item alignment must leave room for wheel-driven growth: {initial:?}, cap={cap:?}"
    );
    wheel(cx, initial.center());
    let grown = view
        .read_with(cx, |view, _| view.list_bounds.get())
        .expect("grown list viewport");
    assert!(
        grown.size.height > initial.size.height,
        "wheel input must grow an aligned popup before scrolling: {initial:?} -> {grown:?}"
    );
    assert_eq!(
        grown.bottom(),
        initial.bottom(),
        "growth must preserve the initial bottom-pinned edge"
    );
    for _ in 0..40 {
        let viewport = view
            .read_with(cx, |view, _| view.list_bounds.get())
            .unwrap();
        if viewport.size.height >= cap {
            break;
        }
        wheel(cx, viewport.center());
    }
    let capped = view
        .read_with(cx, |view, _| view.list_bounds.get())
        .unwrap();
    assert_eq!(
        capped.size.height, cap,
        "growth must stop at the measured collision viewport cap"
    );
    let before = view
        .read_with(cx, |view, _| {
            view.measurements.borrow()["item:Option 39"]
                .window_bounds
                .get()
        })
        .unwrap();
    wheel(cx, capped.center());
    let after = view
        .read_with(cx, |view, _| {
            view.measurements.borrow()["item:Option 39"]
                .window_bounds
                .get()
        })
        .unwrap();
    assert_eq!(
        view.read_with(cx, |view, _| view.list_bounds.get())
            .unwrap(),
        capped
    );
    assert!(
        after.top() < before.top(),
        "once capped, wheel input must move content through normal bounded scrolling"
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(0))
    );
}

#[gpui::test]
fn arrow_hover_clears_keyboard_highlight_before_enter_without_leaving_the_field(
    cx: &mut TestAppContext,
) {
    for field in [false, true] {
        let (view, cx) = cx.add_window_view(move |_, _| {
            let mut view = Harness::new();
            view.option_count = 40;
            view.list_max_height = Some(px(120.));
            view.align_with_trigger = false;
            view.scroll_arrows = true;
            view.field = field;
            view.validation = FieldValidationMode::OnBlur;
            view
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        if field {
            click_field_label(cx);
        } else {
            focus_trigger(cx);
        }
        key(cx, "down");
        key(cx, "down");
        let down = cx
            .debug_bounds("scroll-down")
            .expect("scrollable list exposes its down arrow");
        cx.simulate_mouse_move(down.center(), None, Modifiers::default());
        draw(cx);
        key(cx, "enter");
        assert!(
            view.read_with(cx, |view, _| view.open),
            "arrow hover must clear the previous keyboard option before the first timer tick"
        );
        assert!(
            view.read_with(cx, |view, _| view.value_requests.is_empty()),
            "Enter must not commit the stale Fuji highlight"
        );
        assert_eq!(
            view.read_with(cx, |view, _| view.validation_calls.get()),
            0,
            "arrow interaction must stay inside the field focus boundary"
        );
        key(cx, "down");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(Some(0)),
            "navigation after clearing highlight must restart from the first enabled option"
        );
    }
}

#[gpui::test]
fn arrow_hover_clears_highlight_when_option_hover_highlighting_is_disabled(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.option_count = 40;
        view.list_max_height = Some(px(120.));
        view.align_with_trigger = false;
        view.scroll_arrows = true;
        view.highlight_on_hover = false;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "down");
    let down = cx.debug_bounds("scroll-down").expect("down arrow");
    cx.simulate_mouse_move(down.center(), None, Modifiers::default());
    draw(cx);
    key(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(view.read_with(cx, |view, _| view.value_requests.is_empty()));
}

#[gpui::test]
fn repeated_arrow_scroll_clears_a_new_keyboard_highlight(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.option_count = 40;
        view.list_max_height = Some(px(120.));
        view.align_with_trigger = false;
        view.scroll_arrows = true;
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    let down = cx.debug_bounds("scroll-down").expect("down arrow");
    cx.simulate_mouse_move(down.center(), None, Modifiers::default());
    draw(cx);
    while cx.executor().tick() {}
    key(cx, "down");
    let before = cx.debug_bounds("option-2").expect("row before repeat tick");
    cx.executor().advance_clock(Duration::from_millis(40));
    while cx.executor().tick() {}
    draw(cx);
    assert!(
        cx.debug_bounds("option-2").unwrap().top() < before.top(),
        "the explicit 40ms tick must move real content"
    );
    key(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(
        view.read_with(cx, |view, _| view.value_requests.is_empty()),
        "each arrow tick must clear an option highlighted after hover started"
    );
    view.update(cx, |view, cx| {
        view.option_count = 3;
        cx.notify();
    });
    draw(cx);
    assert!(
        cx.debug_bounds("scroll-down").is_none(),
        "removing overflow must hide the active arrow"
    );
    key(cx, "down");
    cx.executor().advance_clock(Duration::from_millis(40));
    while cx.executor().tick() {}
    draw(cx);
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(0)),
        "a hidden arrow must cancel its timer instead of clearing the new keyboard highlight"
    );
}

// Keyboard fixtures use real registered controls and ancestor actions.
gpui::actions!(select_binding_fixture, [AncestorShortcut]);
#[derive(Clone, Copy, Debug)]
enum BindingPhase {
    Closed,
    Open,
    ReadOnlyClosed,
    MultipleClosed,
    MultipleOpen,
}
struct BindingFixture {
    phase: BindingPhase,
    open: bool,
    selected: Selection<u8>,
    requests: Vec<SelectOpenChangeReason>,
    ancestor_hits: Rc<Cell<usize>>,
    highlighted: Rc<RefCell<BTreeMap<u8, bool>>>,
    before: FocusHandle,
    after: FocusHandle,
}
impl BindingFixture {
    fn new(phase: BindingPhase, cx: &mut App) -> Self {
        Self {
            phase,
            open: matches!(phase, BindingPhase::Open | BindingPhase::MultipleOpen),
            selected: if matches!(
                phase,
                BindingPhase::MultipleClosed | BindingPhase::MultipleOpen
            ) {
                Selection::Multiple(Vec::new())
            } else {
                Selection::Single(None)
            },
            requests: Vec::new(),
            ancestor_hits: Rc::default(),
            highlighted: Rc::default(),
            before: cx.focus_handle(),
            after: cx.focus_handle(),
        }
    }
}
impl Render for BindingFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.highlighted.borrow_mut().clear();
        let mut trigger = SelectTrigger::new("bound-trigger")
            .w(px(160.))
            .h(px(28.))
            .child(SelectValue::new("Choose fruit"));
        trigger.control.element = trigger
            .control
            .element
            .debug_selector(|| "bound-trigger".into());
        let open_change = cx.listener(|this, event: &(bool, SelectOpenChangeReason), _, cx| {
            this.open = event.0;
            this.requests.push(event.1);
            cx.notify();
        });
        let value_change = cx.listener(|this, value: &Selection<u8>, _, cx| {
            this.selected = value.clone();
            cx.notify();
        });
        let mut select = Select::new("bound-select", self.selected.clone(), self.open)
            .read_only(matches!(self.phase, BindingPhase::ReadOnlyClosed))
            .trigger(trigger)
            .popup(SelectPopup::new("bound-popup").w(px(200.)))
            .list(SelectList::new("bound-list"))
            .on_open_change(move |open, reason, window, cx| {
                open_change(&(open, reason), window, cx)
            })
            .on_value_change(move |value, _, window, cx| value_change(value, window, cx));
        for (index, text) in [(0, "Alpha"), (1, "Fuji"), (2, "富士"), (3, "Éclair")] {
            let highlighted = self.highlighted.clone();
            select = select.item(
                SelectItem::new(index as usize, index, text)
                    .h(px(28.))
                    .child_with_state(move |state| {
                        highlighted.borrow_mut().insert(index, state.highlighted);
                        SelectItemText::new()
                    }),
            );
        }
        let hits = self.ancestor_hits.clone();
        div()
            .key_context("SelectBindingFixture")
            .on_action(move |_: &AncestorShortcut, _, _| hits.set(hits.get() + 1))
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(24.))
            .child(
                Button::new("bound-before")
                    .track_focus(&self.before)
                    .h(px(24.))
                    .child("Before"),
            )
            .child(select)
            .child(
                Button::new("bound-after")
                    .track_focus(&self.after)
                    .h(px(24.))
                    .child("After"),
            )
    }
}
#[derive(Clone, Copy, Debug)]
enum BoundKeyOutcome {
    Open,
    Closed(PopupDismissReason),
    Select(u8),
    Highlight(u8),
    MultipleSelect(u8),
    Ancestor,
}
fn bound_key_observation(
    cx: &mut TestAppContext,
    binding: &'static str,
    input: &'static str,
    phase: BindingPhase,
    expected: BoundKeyOutcome,
) -> Option<String> {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            binding,
            AncestorShortcut,
            Some("SelectBindingFixture"),
        )])
    });
    let (view, cx) = cx.add_window_view(|_, cx| BindingFixture::new(phase, cx));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    if !view.read_with(cx, |view, _| view.open) {
        focus_trigger(cx);
    }
    key(cx, input);
    view.read_with(cx, |view, _| {
        let hits = view.ancestor_hits.get();
        let valid = match expected {
            BoundKeyOutcome::Open => hits == 0 && view.open,
            BoundKeyOutcome::Closed(reason) => hits == 0 && !view.open
                && view.requests.last() == Some(&SelectOpenChangeReason::Dismiss(reason)),
            BoundKeyOutcome::Select(index) => hits == 0 && view.selected == Selection::Single(Some(index)),
            BoundKeyOutcome::Highlight(index) => hits == 0 && view.open
                && view.highlighted.borrow().get(&index) == Some(&true),
            BoundKeyOutcome::MultipleSelect(index) => hits == 0 && view.open
                && view.selected == Selection::Multiple(vec![index]),
            BoundKeyOutcome::Ancestor => hits == 1,
        };
        (!valid).then(|| format!("binding={binding:?} input={input:?} phase={phase:?} expected={expected:?} actual hits={hits} open={} selected={:?} requests={:?} highlighted={:?}",
            view.open,view.selected,view.requests,view.highlighted.borrow()))
    })
}
#[gpui::test]
fn ancestor_bound_owned_select_keys_reach_the_select(cx: &mut TestAppContext) {
    use BindingPhase::{Closed, MultipleOpen, Open};
    use BoundKeyOutcome::{
        Closed as Close, Highlight, MultipleSelect, Open as Opens, Select as Chooses,
    };
    let cases = [
        ("tab", Open, Close(PopupDismissReason::TabForward)),
        ("shift-tab", Open, Close(PopupDismissReason::TabBackward)),
        ("escape", Open, Close(PopupDismissReason::EscapeKey)),
        ("up", Open, Highlight(3)),
        ("down", Open, Highlight(1)),
        ("home", Open, Highlight(0)),
        ("end", Open, Highlight(3)),
        ("enter", Open, Chooses(0)),
        ("space", Open, Chooses(0)),
        ("up", Closed, Opens),
        ("down", Closed, Opens),
        ("enter", Closed, Opens),
        ("space", Closed, Opens),
        ("f", Closed, Chooses(1)),
        ("f", Open, Highlight(1)),
        ("富", Closed, Chooses(2)),
        ("富", Open, Highlight(2)),
        ("é", Closed, Chooses(3)),
        ("é", Open, Highlight(3)),
        ("enter", MultipleOpen, MultipleSelect(0)),
        ("shift-up", Open, Highlight(3)),
        ("shift-down", Open, Highlight(1)),
        ("shift-home", Open, Highlight(0)),
        ("shift-end", Open, Highlight(3)),
        ("shift-enter", Open, Chooses(0)),
        ("shift-space", Open, Chooses(0)),
    ];
    let failures = cases
        .into_iter()
        .filter_map(|(key, phase, expected)| bound_key_observation(cx, key, key, phase, expected))
        .collect::<Vec<_>>();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
#[gpui::test]
fn ancestor_bound_unowned_select_keys_keep_their_shortcut(cx: &mut TestAppContext) {
    use BindingPhase::{Closed, MultipleClosed, Open, ReadOnlyClosed};
    let cases = [
        ("tab", Closed),
        ("shift-tab", Closed),
        ("escape", Closed),
        ("home", Closed),
        ("end", Closed),
        ("left", Open),
        ("right", Open),
        ("pageup", Open),
        ("pagedown", Open),
        ("ctrl-f", Open),
        ("alt-f", Open),
        ("cmd-f", Open),
        ("ctrl-up", Open),
        ("alt-down", Open),
        ("cmd-enter", Open),
        ("f", ReadOnlyClosed),
        ("富", MultipleClosed),
    ];
    let failures = cases
        .into_iter()
        .filter_map(|(key, phase)| {
            bound_key_observation(cx, key, key, phase, BoundKeyOutcome::Ancestor)
        })
        .collect::<Vec<_>>();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[gpui::test]
fn text_actions_preserve_explicit_focused_key_bindings(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "f",
            AncestorShortcut,
            Some("KinuSelect"),
        )]);
    });
    for phase in [BindingPhase::Closed, BindingPhase::Open] {
        assert!(
            bound_key_observation(cx, "f", "f", phase, BoundKeyOutcome::Ancestor).is_none(),
            "an explicit binding in the focused context takes priority over text"
        );
    }
}

#[gpui::test]
fn produced_and_unmatched_text_stay_owned_by_the_focused_select(cx: &mut TestAppContext) {
    for phase in [BindingPhase::Closed, BindingPhase::Open] {
        for (key_name, produced, expected) in [("z", None, None), ("shift-q", Some("F"), Some(1))] {
            cx.update(|cx| {
                cx.bind_keys([gpui::KeyBinding::new(
                    key_name,
                    AncestorShortcut,
                    Some("SelectBindingFixture"),
                )]);
            });
            let (view, cx) = cx.add_window_view(|_, cx| BindingFixture::new(phase, cx));
            cx.update(|window, _| window.activate_window());
            draw(cx);
            if matches!(phase, BindingPhase::Closed) {
                focus_trigger(cx);
            }
            let mut keystroke = Keystroke::parse(key_name).expect("test key");
            keystroke.key_char = produced.map(str::to_owned);
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(KeyUpEvent { keystroke });
            draw(cx);
            view.read_with(cx, |view, _| {
                assert_eq!(
                    view.ancestor_hits.get(),
                    0,
                    "owned text must not reach the ancestor"
                );
                assert!(
                    view.requests.is_empty(),
                    "typeahead does not request open changes"
                );
                if matches!(phase, BindingPhase::Closed) {
                    assert_eq!(view.selected, Selection::Single(expected));
                    assert!(!view.open);
                } else {
                    assert_eq!(view.selected, Selection::Single(None));
                    assert!(view.open);
                    assert_eq!(
                        view.highlighted.borrow().get(&expected.unwrap_or(0)),
                        Some(&true)
                    );
                }
            });
        }
    }
}

#[gpui::test]
fn text_replay_keeps_select_ownership_after_typeahead_moves_option_focus(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([
            gpui::KeyBinding::new("f g", AncestorShortcut, Some("KinuSelect")),
            gpui::KeyBinding::new("z", AncestorShortcut, Some("SelectBindingFixture")),
        ]);
    });
    for phase in [BindingPhase::Closed, BindingPhase::Open] {
        let (view, cx) = cx.add_window_view(|_, cx| BindingFixture::new(phase, cx));
        cx.update(|window, _| window.activate_window());
        draw(cx);
        if matches!(phase, BindingPhase::Closed) {
            focus_trigger(cx);
        }
        key(cx, "f->f");
        assert!(cx.update(|window, _| window.has_pending_keystrokes()));
        key(cx, "z->z");
        assert!(!cx.update(|window, _| window.has_pending_keystrokes()));
        view.read_with(cx, |view, _| {
            assert_eq!(view.ancestor_hits.get(), 0);
            assert!(view.requests.is_empty());
            if matches!(phase, BindingPhase::Open) {
                assert_eq!(view.highlighted.borrow().get(&1), Some(&true));
                assert_eq!(view.selected, Selection::Single(None));
                assert!(view.open);
            } else {
                assert_eq!(view.selected, Selection::Single(Some(1)));
                assert!(!view.open);
            }
        });
        if matches!(phase, BindingPhase::Open) {
            key(cx, "enter");
            assert_eq!(
                view.read_with(cx, |view, _| view.selected.clone()),
                Selection::Single(Some(1))
            );
        }
    }
}

#[gpui::test]
fn typing_space_keeps_typeahead_ownership_ahead_of_ancestor_activation(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "space",
            AncestorShortcut,
            Some("SelectBindingFixture"),
        )]);
    });
    for phase in [BindingPhase::Closed, BindingPhase::Open] {
        let (view, cx) = cx.add_window_view(|_, cx| BindingFixture::new(phase, cx));
        cx.update(|window, _| window.activate_window());
        draw(cx);
        if matches!(phase, BindingPhase::Closed) {
            focus_trigger(cx);
        }
        key(cx, "f");
        let selection = view.read_with(cx, |view, _| view.selected.clone());
        key(cx, "space");
        view.read_with(cx, |view, _| {
            assert_eq!(view.ancestor_hits.get(), 0);
            assert_eq!(view.open, matches!(phase, BindingPhase::Open));
            assert_eq!(view.selected, selection);
            assert!(view.requests.is_empty());
        });
    }
}

struct EditableOption {
    open: bool,
    value: Selection<u8>,
    input_focus: FocusHandle,
    text: SharedString,
    selection: Option<crate::InputSelection>,
    submissions: usize,
    inner_open_requests: usize,
}
impl Render for EditableOption {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &SharedString, _, cx| {
            this.text = value.clone();
            cx.notify();
        });
        let selection = cx.listener(|this, value: &crate::InputSelection, _, cx| {
            this.selection = Some(value.clone());
            cx.notify();
        });
        let submit = cx.listener(|this, _: &SharedString, _, cx| {
            this.submissions += 1;
            cx.notify();
        });
        let open = cx.listener(|this, value: &bool, _, cx| {
            this.open = *value;
            cx.notify();
        });
        let value = cx.listener(|this, value: &Selection<u8>, _, cx| {
            this.value = value.clone();
            cx.notify();
        });
        let inner_change = cx.listener(|this, _: &bool, _, cx| {
            this.inner_open_requests += 1;
            cx.notify();
        });
        let inner = Select::new(
            "nested-closed-select",
            Selection::Single(None::<u16>),
            false,
        )
        .trigger(SelectTrigger::new("nested-trigger").child(SelectValue::new("Nested")))
        .on_open_change(move |open, _, window, cx| inner_change(&open, window, cx))
        .item(SelectItem::new("nested-only", 2, "Nested option").child(SelectItemText::new()));
        Select::new("editable-option-select", self.value.clone(), self.open)
            .trigger(SelectTrigger::new("trigger").child(SelectValue::new("Choose")))
            .popup(SelectPopup::new("popup").w(px(240.)))
            .positioner(SelectPositioner::new().align_item_with_trigger(false))
            .on_open_change(move |next, _, window, cx| open(&next, window, cx))
            .on_value_change(move |next, _, window, cx| value(next, window, cx))
            .item(
                SelectItem::new("editable-option", 0, "Editable")
                    .child(
                        crate::Input::new("nested-input", self.text.clone())
                            .track_focus(&self.input_focus)
                            .on_select(selection)
                            .on_change(change)
                            .on_submit(submit)
                            .w(px(180.))
                            .h(px(28.)),
                    )
                    .child(inner),
            )
            .item(SelectItem::new("last-option", 1, "Last").child(SelectItemText::new()))
    }
}

#[gpui::test]
fn focused_editable_option_child_keeps_its_own_home_end_and_submit(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| EditableOption {
        open: true,
        value: Selection::Single(None),
        input_focus: cx.focus_handle(),
        text: "Fuji".into(),
        selection: None,
        submissions: 0,
        inner_open_requests: 0,
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let option_focus = cx.update(|window, cx| window.focused(cx).expect("first option focus"));
    cx.update(|window, cx| {
        let focus = view.read(cx).input_focus.clone();
        focus.focus(window, cx);
    });
    // Dispatch without an explicit draw: the focus change must refresh key contexts first.
    key(cx, "home");
    cx.update(|window, cx| assert!(view.read(cx).input_focus.is_focused(window)));
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone().unwrap().range),
        0..0
    );
    key(cx, "end");
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone().unwrap().range),
        4..4
    );
    key(cx, "enter");
    view.read_with(cx, |view, _| {
        assert_eq!(view.submissions, 1);
        assert!(view.open);
        assert_eq!(view.value, Selection::Single(None));
    });
    cx.simulate_input("l");
    draw(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.text.as_ref(), "Fujil");
        assert_eq!(view.value, Selection::Single(None));
        assert!(view.open);
    });
    cx.update(|window, cx| assert!(view.read(cx).input_focus.is_focused(window)));
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    cx.update(|window, cx| {
        let focused = window
            .focused(cx)
            .expect("the nested trigger is the next tab stop");
        assert_ne!(focused, view.read(cx).input_focus);
        assert_ne!(focused, option_focus);
    });
    key(cx, "escape");
    view.read_with(cx, |view, _| {
        assert!(
            !view.open,
            "a closed nested trigger must not consume its outer layer's Escape"
        );
        assert_eq!(view.inner_open_requests, 0);
        assert_eq!(view.value, Selection::Single(None));
    });
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).input_focus.clone();
        focus.focus(window, cx);
    });
    cx.update(|window, cx| window.focus_prev(cx));
    key(cx, "end");
    key(cx, "enter");
    view.read_with(cx, |view, _| {
        assert!(!view.open);
        assert_eq!(view.value, Selection::Single(Some(1)));
        assert_eq!(view.submissions, 1);
    });
}

#[gpui::test]
fn value_renderer_receives_the_actual_single_and_ordered_multiple_selection(
    cx: &mut TestAppContext,
) {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let observed = observed.clone();
        move |_, _| {
            let mut view = Harness::new();
            view.typed_values = Some(observed);
            view
        }
    });
    draw(cx);
    assert_eq!(observed.borrow().last(), Some(&Selection::Single(None)));
    view.update(cx, |view, cx| {
        view.selected = Selection::Single(Some(2));
        cx.notify();
    });
    draw(cx);
    assert_eq!(observed.borrow().last(), Some(&Selection::Single(Some(2))));
    view.update(cx, |view, cx| {
        view.selected = Selection::Multiple(vec![2, 0]);
        cx.notify();
    });
    draw(cx);
    assert_eq!(
        observed.borrow().last(),
        Some(&Selection::Multiple(vec![2, 0]))
    );
    view.update(cx, |view, cx| {
        view.selected = Selection::Multiple(Vec::new());
        cx.notify();
    });
    draw(cx);
    assert_eq!(
        observed.borrow().last(),
        Some(&Selection::Multiple(Vec::new()))
    );
    let measurements = view.read_with(cx, |view, _| view.measurements.clone());
    assert_eq!(
        measurements.borrow()["value"]
            .window_bounds
            .get()
            .expect("real value box")
            .size,
        gpui::size(view.read_with(cx, |view, _| view.trigger_width), px(38.))
    );
    assert_eq!(
        cx.debug_bounds("typed-value-content")
            .expect("real callback child")
            .size,
        gpui::size(px(64.), px(38.))
    );
}

#[derive(Clone, Copy)]
enum ValueContentOrder {
    Renderer,
    ChildrenThenRenderer,
    RendererThenChildren,
    RendererThenEmpty,
    EmptyThenRenderer,
    RendererThenChildrenTwice,
    EmptyRenderer,
}
#[derive(IntoElement)]
struct ObserveValue {
    value: SelectValue,
    measurement: Rc<RefCell<Option<Rc<TextMeasurement>>>>,
}
impl RenderOnce for ObserveValue {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        *self.measurement.borrow_mut() = Some(
            window
                .element_context::<TextContext>()
                .expect("real trigger context")
                .measurement
                .clone(),
        );
        self.value
    }
}
struct ValuePriorityHarness {
    order: ValueContentOrder,
    formatter_last: bool,
    callback_calls: Rc<Cell<usize>>,
    renders: Rc<Cell<usize>>,
    formatter_calls: Rc<Cell<usize>>,
    measurement: Rc<RefCell<Option<Rc<TextMeasurement>>>>,
}
fn with_value_renderer(value: SelectValue, calls: Rc<Cell<usize>>) -> SelectValue {
    value.render_value::<u8, _>(move |_| {
        calls.set(calls.get() + 1);
        div().w(px(64.)).h(px(8.))
    })
}
impl Render for ValuePriorityHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let mut value = SelectValue::new("Automatic placeholder")
            .flex()
            .flex_row()
            .items_start();
        if !self.formatter_last {
            let calls = self.formatter_calls.clone();
            value = value.format_labels(move |_| {
                calls.set(calls.get() + 1);
                "Formatted label".into()
            });
        }
        value = match self.order {
            ValueContentOrder::Renderer => with_value_renderer(value, self.callback_calls.clone()),
            ValueContentOrder::ChildrenThenRenderer => with_value_renderer(
                value.child(div().w(px(11.)).h(px(8.))),
                self.callback_calls.clone(),
            ),
            ValueContentOrder::RendererThenChildren => {
                with_value_renderer(value, self.callback_calls.clone())
                    .child(div().w(px(11.)).h(px(8.)))
            }
            ValueContentOrder::RendererThenEmpty => {
                with_value_renderer(value, self.callback_calls.clone())
                    .children(Vec::<AnyElement>::new())
            }
            ValueContentOrder::EmptyThenRenderer => with_value_renderer(
                value.children(Vec::<AnyElement>::new()),
                self.callback_calls.clone(),
            ),
            ValueContentOrder::RendererThenChildrenTwice => {
                with_value_renderer(value, self.callback_calls.clone())
                    .child(div().w(px(11.)).h(px(8.)))
                    .child(div().w(px(7.)).h(px(8.)))
            }
            ValueContentOrder::EmptyRenderer => {
                let calls = self.callback_calls.clone();
                value.render_value::<u8, _>(move |_| {
                    calls.set(calls.get() + 1);
                    gpui::Empty
                })
            }
        };
        if self.formatter_last {
            let calls = self.formatter_calls.clone();
            value = value.format_labels(move |_| {
                calls.set(calls.get() + 1);
                "Formatted label".into()
            });
        }
        div().p(px(20.)).child(
            Select::new("priority", Selection::Single(Some(1u8)), false)
                .trigger(
                    SelectTrigger::new("trigger")
                        .flex()
                        .flex_row()
                        .items_start()
                        .w(px(200.))
                        .child(ObserveValue {
                            value,
                            measurement: self.measurement.clone(),
                        }),
                )
                .item(SelectItem::new("one", 1, "One")),
        )
    }
}
#[gpui::test]
fn value_renderer_and_explicit_children_are_last_write_and_keep_formatter_lazy(
    cx: &mut TestAppContext,
) {
    for formatter_last in [false, true] {
        for (order, width, callback_calls) in [
            (ValueContentOrder::Renderer, 64., 1),
            (ValueContentOrder::ChildrenThenRenderer, 64., 1),
            (ValueContentOrder::RendererThenChildren, 11., 0),
            (ValueContentOrder::RendererThenEmpty, 0., 0),
            (ValueContentOrder::EmptyThenRenderer, 64., 1),
            (ValueContentOrder::RendererThenChildrenTwice, 18., 0),
            (ValueContentOrder::EmptyRenderer, 0., 1),
        ] {
            let renders = Rc::new(Cell::new(0));
            let callback = Rc::new(Cell::new(0));
            let formatter = Rc::new(Cell::new(0));
            let measurement = Rc::new(RefCell::new(None));
            let (_, cx) = cx.add_window_view({
                let renders = renders.clone();
                let callback = callback.clone();
                let formatter = formatter.clone();
                let measurement = measurement.clone();
                move |_, _| ValuePriorityHarness {
                    order,
                    formatter_last,
                    callback_calls: callback,
                    renders,
                    formatter_calls: formatter,
                    measurement,
                }
            });
            draw(cx);
            assert_eq!(
                callback.get(),
                callback_calls * renders.get(),
                "one callback per actual view render, including initial focus frames"
            );
            assert_eq!(
                formatter.get(),
                0,
                "explicit content must not evaluate automatic formatting"
            );
            assert_eq!(
                measurement
                    .borrow()
                    .as_ref()
                    .expect("measured value")
                    .window_bounds
                    .get()
                    .expect("real value box")
                    .size
                    .width,
                px(width)
            );
        }
    }
}

struct WrongValueOwner;
impl Render for WrongValueOwner {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let inner = Select::new("inner-u16", Selection::Single(Some(20u16)), false)
            .trigger(SelectTrigger::new("inner-trigger").child(
                SelectValue::new("").render_value::<u8, _>(|_| -> gpui::Div {
                    panic!("the renderer must not receive an outer selection")
                }),
            ))
            .item(SelectItem::new("twenty", 20, "Twenty"));
        Select::new("outer-u8", Selection::Single(Some(1u8)), false)
            .trigger(SelectTrigger::new("outer-trigger").child(inner))
            .item(SelectItem::new("one", 1, "One"))
    }
}
#[gpui::test]
#[should_panic(expected = "closest Select inner-u16 owns Selection<u16>")]
fn value_renderer_rejects_the_closest_wrong_type_instead_of_reading_an_outer_root(
    cx: &mut TestAppContext,
) {
    let (_, cx) = cx.add_window_view(|_, _| WrongValueOwner);
    draw(cx);
}
struct WrongValueTrigger;
impl Render for WrongValueTrigger {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut inner = Select::new("inner-same-type", Selection::Single(Some(2u8)), false)
            .trigger(SelectTrigger::new("inner-trigger").child(SelectValue::new("")))
            .item(SelectItem::new("two", 2, "Two"));
        inner.element = inner
            .element
            .child(SelectValue::new("").render_value::<u8, _>(|_| div()));
        Select::new("outer", Selection::Single(Some(1u8)), false)
            .trigger(SelectTrigger::new("outer-trigger").child(inner))
            .item(SelectItem::new("one", 1, "One"))
    }
}
#[gpui::test]
#[should_panic(expected = "cannot use another Select's trigger value context")]
fn value_renderer_rejects_an_outer_trigger_context_even_when_the_value_types_match(
    cx: &mut TestAppContext,
) {
    let (_, cx) = cx.add_window_view(|_, _| WrongValueTrigger);
    draw(cx);
}
struct PartialValueHarness<T: Clone + PartialEq + 'static> {
    selected: Selection<T>,
    items: Vec<(T, &'static str)>,
    open: bool,
    observed: Rc<RefCell<Vec<Selection<T>>>>,
}
impl<T: Clone + PartialEq + 'static> Render for PartialValueHarness<T> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let observed = self.observed.clone();
        let changed = cx.listener(|this, value: &Selection<T>, _, cx| {
            this.selected = value.clone();
            cx.notify();
        });
        let open = cx.listener(|this, &open, _, cx| {
            this.open = open;
            cx.notify();
        });
        let mut select = Select::new("partial-value", self.selected.clone(), self.open)
            .positioner(SelectPositioner::new().align_item_with_trigger(false))
            .trigger(SelectTrigger::new("trigger").w(px(200.)).h(px(32.)).child(
                SelectValue::new("Choose").render_value::<T, _>(move |selection| {
                    observed.borrow_mut().push(selection.clone());
                    div().w(px(64.)).h(px(20.))
                }),
            ))
            .on_value_change(move |value, _, window, cx| changed(value, window, cx))
            .on_open_change(move |value, _, window, cx| open(&value, window, cx));
        for (index, (value, label)) in self.items.iter().enumerate() {
            select = select.item(
                SelectItem::new(("item", index), value.clone(), *label)
                    .h(px(28.))
                    .child(SelectItemText::new()),
            );
        }
        div().p(px(40.)).child(select)
    }
}
#[gpui::test]
fn finite_float_values_support_typed_rendering_and_keyboard_selection(cx: &mut TestAppContext) {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let observed = observed.clone();
        move |_, _| PartialValueHarness {
            selected: Selection::Single(Some(0.5f32)),
            items: vec![(0.5f32, "Half"), (2.5f32, "Two and a half")],
            open: false,
            observed,
        }
    });
    draw(cx);
    assert_eq!(
        observed.borrow().last(),
        Some(&Selection::Single(Some(0.5f32)))
    );
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    key(cx, "down");
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2.5f32))
    );
    assert_eq!(
        observed.borrow().last(),
        Some(&Selection::Single(Some(2.5f32)))
    );
}
#[derive(Clone, Debug, PartialEq)]
struct PartialRecord {
    amount: f32,
    description: &'static str,
}
#[gpui::test]
fn partial_eq_only_records_keep_their_fields_through_rendering_and_selection(
    cx: &mut TestAppContext,
) {
    let first = PartialRecord {
        amount: 0.5,
        description: "first record",
    };
    let second = PartialRecord {
        amount: 2.5,
        description: "second record",
    };
    let observed = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let observed = observed.clone();
        let first = first.clone();
        let second = second.clone();
        move |_, _| PartialValueHarness {
            selected: Selection::Single(Some(first.clone())),
            items: vec![(first, "First"), (second, "Second")],
            open: false,
            observed,
        }
    });
    draw(cx);
    assert_eq!(
        observed.borrow().last(),
        Some(&Selection::Single(Some(first)))
    );
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    key(cx, "down");
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(second.clone()))
    );
    assert_eq!(
        observed.borrow().last(),
        Some(&Selection::Single(Some(second)))
    );
}
struct ValueCacheProbe {
    renders: usize,
    retained: usize,
    selection: Option<Rc<Selection<u8>>>,
    prepaint: Rc<RefCell<Option<Rc<Selection<u8>>>>>,
    paint: Rc<RefCell<Option<Rc<Selection<u8>>>>>,
}
impl Render for ValueCacheProbe {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        let context = window
            .element_context::<ValueContext<u8>>()
            .expect("typed trigger scope");
        let owner = window
            .element_context::<ValueOwner>()
            .expect("closest root scope");
        assert_eq!(context.owner, owner.entity);
        self.selection = Some(context.value.clone());
        let prepaint = self.prepaint.clone();
        let paint = self.paint.clone();
        gpui::canvas(
            move |_, window, _| {
                *prepaint.borrow_mut() = Some(
                    window
                        .element_context::<ValueContext<u8>>()
                        .expect("prepaint typed scope")
                        .value
                        .clone(),
                );
            },
            move |_, _, window, _| {
                *paint.borrow_mut() = Some(
                    window
                        .element_context::<ValueContext<u8>>()
                        .expect("paint typed scope")
                        .value
                        .clone(),
                );
            },
        )
        .size_full()
    }
}
#[gpui::test]
fn typed_value_content_tracks_cached_and_deferred_snapshots_without_replacing_its_view(
    cx: &mut TestAppContext,
) {
    for placement in [StateProbePlacement::Inline, StateProbePlacement::Deferred] {
        let prepaint = Rc::new(RefCell::new(None));
        let paint = Rc::new(RefCell::new(None));
        let (view, cx) = cx.add_window_view({
            let prepaint = prepaint.clone();
            let paint = paint.clone();
            move |_, cx| {
                let probe = cx.new(|_| ValueCacheProbe {
                    renders: 0,
                    retained: 73,
                    selection: None,
                    prepaint,
                    paint,
                });
                let mut view = Harness::new();
                view.value_probe = Some(probe);
                view.value_probe_placement = placement;
                view.selected = Selection::Single(Some(0));
                view
            }
        });
        draw(cx);
        let probe = view.read_with(cx, |view, _| {
            view.value_probe
                .as_ref()
                .expect("retained value view")
                .clone()
        });
        let initial = probe.read_with(cx, |probe, _| probe.renders);
        assert_eq!(
            probe.read_with(cx, |probe, _| probe
                .selection
                .as_ref()
                .expect("render value")
                .as_ref()
                .clone()),
            Selection::Single(Some(0))
        );
        view.update(cx, |_, cx| cx.notify());
        draw(cx);
        assert_eq!(
            probe.read_with(cx, |probe, _| probe.renders),
            initial,
            "an unchanged full context snapshot must reuse the cached view"
        );
        view.update(cx, |view, cx| {
            view.selected = Selection::Multiple(vec![2, 0]);
            cx.notify();
        });
        draw(cx);
        let current = probe.read_with(cx, |probe, _| {
            assert_eq!(probe.retained, 73);
            assert!(probe.renders > initial);
            probe
                .selection
                .as_ref()
                .expect("current render snapshot")
                .clone()
        });
        assert_eq!(current.as_ref(), &Selection::Multiple(vec![2, 0]));
        assert!(Rc::ptr_eq(
            &current,
            prepaint.borrow().as_ref().expect("prepaint snapshot")
        ));
        assert!(
            Rc::ptr_eq(&current, paint.borrow().as_ref().expect("paint snapshot")),
            "scope clones share the immutable accepted selection"
        );
    }
}
#[gpui::test]
fn typed_value_content_keeps_registered_accessibility_labels_and_accessible_selection(
    cx: &mut TestAppContext,
) {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let observed = observed.clone();
        move |_, _| {
            let mut view = Harness::new();
            view.typed_values = Some(observed);
            view.selected = Selection::Single(Some(2));
            view.align_with_trigger = false;
            view
        }
    });
    activate_accessibility(cx);
    draw(cx);
    let tree = accessibility_tree(cx);
    let trigger = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "ComboBox")
        .expect("native combobox");
    assert_eq!(trigger.aria.value.as_deref(), Some("Fuji"));
    accessible_click(cx, trigger);
    let tree = accessibility_tree(cx);
    let option = tree
        .nodes
        .values()
        .find(|node| {
            node.aria.role == "ListBoxOption" && node.aria.label.as_deref() == Some("Gala")
        })
        .expect("registered option");
    accessible_click(cx, option);
    assert_eq!(observed.borrow().last(), Some(&Selection::Single(Some(0))));
    let tree = accessibility_tree(cx);
    let trigger = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "ComboBox")
        .expect("native combobox");
    assert_eq!(trigger.aria.value.as_deref(), Some("Gala"));
    assert_eq!(
        view.read_with(cx, |view, _| view
            .value_requests
            .last()
            .map(|entry| entry.1)),
        Some(SelectValueChangeReason::Accessibility)
    );
}
#[gpui::test]
fn typed_value_content_preserves_field_binding_validation_and_keyboard_changes(
    cx: &mut TestAppContext,
) {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let observed = observed.clone();
        move |_, _| {
            let mut view = Harness::new();
            view.field = true;
            view.typed_values = Some(observed);
            view.validation = FieldValidationMode::OnBlur;
            view.align_with_trigger = false;
            view
        }
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let actions = view.read_with(cx, |view, _| view.actions.clone());
    cx.update(|window, _| actions.validate(window));
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.invalid));
    click_field_label(cx);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(observed.borrow().last(), Some(&Selection::Single(Some(0))));
    assert!(!view.read_with(cx, |view, _| view.invalid));
    assert_eq!(
        view.read_with(cx, |view, _| view
            .value_requests
            .last()
            .map(|entry| entry.1)),
        Some(SelectValueChangeReason::Keyboard)
    );
}
#[derive(Clone, Debug, PartialEq)]
struct SubmissionChoice {
    code: &'static str,
    priority: u8,
}
fn submission_choice(code: &'static str, priority: u8) -> SubmissionChoice {
    SubmissionChoice { code, priority }
}
fn project_submission_choice(
    value: &Selection<SubmissionChoice>,
    prefix: &str,
) -> crate::FormValue {
    let encode = |choice: &SubmissionChoice| {
        crate::FormValue::Text(format!("{prefix}{}", choice.code).into())
    };
    match value {
        Selection::Single(None) => crate::FormValue::Empty,
        Selection::Single(Some(choice)) => encode(choice),
        Selection::Multiple(values) => crate::FormValue::List(values.iter().map(encode).collect()),
    }
}
struct SubmissionHarness {
    selected: Selection<SubmissionChoice>,
    open: bool,
    trigger_disabled: bool,
    disabled: bool,
    field_disabled: bool,
    read_only: bool,
    required: bool,
    reject_value: bool,
    prefix: &'static str,
    label: &'static str,
    actions: crate::FormActions,
    submissions: Vec<crate::FormSubmission>,
    requested: Vec<Selection<SubmissionChoice>>,
    displayed: Rc<RefCell<Vec<Selection<SubmissionChoice>>>>,
    validated: Rc<RefCell<Vec<Selection<SubmissionChoice>>>>,
    field_state: Rc<RefCell<Option<crate::FieldState>>>,
}
impl SubmissionHarness {
    fn new(selected: Selection<SubmissionChoice>) -> Self {
        Self {
            selected,
            open: false,
            trigger_disabled: false,
            disabled: false,
            field_disabled: false,
            read_only: false,
            required: false,
            reject_value: false,
            prefix: "wire:",
            label: "Human-readable label",
            actions: crate::FormActions::new(),
            submissions: Vec::new(),
            requested: Vec::new(),
            displayed: Rc::new(RefCell::new(Vec::new())),
            validated: Rc::new(RefCell::new(Vec::new())),
            field_state: Rc::new(RefCell::new(None)),
        }
    }
}
impl Render for SubmissionHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let displayed = self.displayed.clone();
        let mut trigger = SelectTrigger::new("submission-trigger")
            .disabled(self.trigger_disabled)
            .w(px(220.))
            .h(px(32.))
            .child(
                SelectValue::new("Choose").render_value::<SubmissionChoice, _>(move |value| {
                    displayed.borrow_mut().push(value.clone());
                    div().child("Visible presentation")
                }),
            );
        trigger.control.element = trigger
            .control
            .element
            .debug_selector(|| "submission-trigger".into());
        let weak_open = cx.entity().downgrade();
        let mut select = Select::new("submission-select", self.selected.clone(), self.open)
            .disabled(self.disabled)
            .read_only(self.read_only)
            .trigger(trigger)
            .positioner(SelectPositioner::new().align_item_with_trigger(false))
            .popup(SelectPopup::new("submission-popup").w(px(220.)))
            .on_open_change(move |open, _, _, cx| {
                weak_open
                    .update(cx, |view, cx| {
                        view.open = open;
                        cx.notify();
                    })
                    .expect("submission fixture remains mounted");
            });
        let weak = cx.entity().downgrade();
        select = select.on_value_change(move |value, _, _, cx| {
            weak.update(cx, |view, cx| {
                view.requested.push(value.clone());
                if !view.reject_value {
                    view.selected = value.clone();
                }
                cx.notify();
            })
            .expect("submission fixture remains mounted");
        });
        for (code, priority) in [("blocked", 0), ("alpha", 1), ("beta", 2), ("", 1)] {
            let mut item = SelectItem::new(code, submission_choice(code, priority), self.label)
                .h(px(32.))
                .child(SelectItemText::new());
            item.control.element = item
                .control
                .element
                .debug_selector(move || format!("submission-{code}").into());
            select = select.item(item);
        }
        let prefix = self.prefix;
        let validated = self.validated.clone();
        let state = self.field_state.clone();
        let mut field = Field::new("submission-field", select)
            .name_with("choice", move |value| {
                project_submission_choice(value, prefix)
            })
            .disabled(self.field_disabled)
            .validate(move |value| {
                validated.borrow_mut().push(value.clone());
                match value {
                    Selection::Single(Some(choice)) if choice.priority == 0 => {
                        vec!["Choose an allowed priority".into()]
                    }
                    _ => Vec::new(),
                }
            })
            .on_state_change(move |value, _, _| *state.borrow_mut() = Some(value.clone()));
        if self.required {
            field = field.required("Choose an option");
        }
        crate::Form::new("submission-form")
            .actions(&self.actions)
            .child(field)
            .on_submit(
                cx.listener(|view, submission: &crate::FormSubmission, _, cx| {
                    view.submissions.push(submission.clone());
                    cx.notify();
                }),
            )
    }
}
fn submit_selection(view: &Entity<SubmissionHarness>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| view.read(cx).actions.submit(window));
    draw(cx);
}
#[gpui::test]
fn named_select_projection_preserves_cardinality_order_and_disabled_contract(
    cx: &mut TestAppContext,
) {
    let alpha = submission_choice("alpha", 1);
    let beta = submission_choice("beta", 2);
    for (selection, expected) in [
        (Selection::Single(None), crate::FormValue::Empty),
        (
            Selection::Single(Some(alpha.clone())),
            crate::FormValue::Text("wire:alpha".into()),
        ),
        (
            Selection::Multiple(Vec::new()),
            crate::FormValue::List(Vec::new()),
        ),
        (
            Selection::Multiple(vec![beta.clone(), alpha.clone()]),
            crate::FormValue::List(vec![
                crate::FormValue::Text("wire:beta".into()),
                crate::FormValue::Text("wire:alpha".into()),
            ]),
        ),
    ] {
        let (view, cx) = cx.add_window_view(|_, _| SubmissionHarness::new(selection.clone()));
        draw(cx);
        submit_selection(&view, cx);
        view.read_with(cx, |view, _| {
            assert_eq!(view.submissions.len(), 1);
            let values = &view.submissions[0].values;
            assert_eq!(
                values.entries().len(),
                1,
                "a multiple selection is one named list entry"
            );
            assert_eq!(values.get("choice"), Some(&expected));
            assert!(
                view.displayed
                    .borrow()
                    .iter()
                    .all(|value| value == &selection)
            );
            assert!(
                view.validated
                    .borrow()
                    .iter()
                    .all(|value| value == &selection)
            );
        });
    }
    for (disabled, field_disabled, read_only, included) in [
        (true, false, false, false),
        (false, true, false, false),
        (false, false, true, true),
    ] {
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut view = SubmissionHarness::new(Selection::Single(Some(alpha.clone())));
            view.disabled = disabled;
            view.field_disabled = field_disabled;
            view.read_only = read_only;
            view
        });
        draw(cx);
        submit_selection(&view, cx);
        view.read_with(cx, |view, _| {
            assert_eq!(view.submissions.len(), 1);
            assert_eq!(
                view.submissions[0].values.entries().len(),
                usize::from(included)
            );
            assert_eq!(
                view.submissions[0].values.get("choice"),
                included.then_some(&crate::FormValue::Text("wire:alpha".into()))
            );
        });
    }
}
#[gpui::test]
fn named_select_projection_updates_values_and_encoder_without_using_display_content(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| {
        SubmissionHarness::new(Selection::Single(Some(submission_choice("alpha", 1))))
    });
    draw(cx);
    submit_selection(&view, cx);
    view.update(cx, |view, cx| {
        view.label = "Changed visible label";
        view.prefix = "updated:";
        view.selected = Selection::Multiple(vec![
            submission_choice("beta", 2),
            submission_choice("alpha", 1),
        ]);
        cx.notify();
    });
    draw(cx);
    submit_selection(&view, cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.submissions.len(), 2);
        assert_eq!(
            view.submissions[0].values.get("choice"),
            Some(&crate::FormValue::Text("wire:alpha".into()))
        );
        assert_eq!(
            view.submissions[1].values.get("choice"),
            Some(&crate::FormValue::List(vec![
                crate::FormValue::Text("updated:beta".into()),
                crate::FormValue::Text("updated:alpha".into())
            ]))
        );
        assert_eq!(view.displayed.borrow().last(), Some(&view.selected));
        assert_eq!(view.validated.borrow().last(), Some(&view.selected));
    });
}
#[gpui::test]
fn named_select_projection_keeps_raw_validation_targeted_and_rejected_input_unchanged(
    cx: &mut TestAppContext,
) {
    let blocked = Selection::Single(Some(submission_choice("blocked", 0)));
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = SubmissionHarness::new(blocked.clone());
        view.required = true;
        view.reject_value = true;
        view
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).actions.validate_field("choice", window));
    draw(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.validated.borrow().last(), Some(&blocked));
        assert!(view.field_state.borrow().as_ref().unwrap().invalid());
        assert!(view.submissions.is_empty());
    });
    click(cx, "submission-trigger");
    click(cx, "submission-alpha");
    submit_selection(&view, cx);
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.requested.last(),
            Some(&Selection::Single(Some(submission_choice("alpha", 1))))
        );
        assert_eq!(view.selected, blocked);
        assert!(
            view.submissions.is_empty(),
            "custom raw-value validation blocks the projected submission"
        );
    });
    view.update(cx, |view, cx| {
        view.reject_value = false;
        cx.notify();
    });
    draw(cx);
    click(cx, "submission-trigger");
    click(cx, "submission-alpha");
    submit_selection(&view, cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.submissions.len(), 1);
        assert_eq!(
            view.submissions[0].values.get("choice"),
            Some(&crate::FormValue::Text("wire:alpha".into()))
        );
        assert!(!view.field_state.borrow().as_ref().unwrap().invalid());
    });
    view.update(cx, |view, cx| {
        view.selected = Selection::Single(None);
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).actions.validate_field("choice", window));
    draw(cx);
    submit_selection(&view, cx);
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.submissions.len(),
            1,
            "a required empty selection cannot submit"
        );
        assert!(view.field_state.borrow().as_ref().unwrap().invalid());
    });
}
#[gpui::test]
fn named_select_projection_keeps_required_based_on_the_raw_selection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = SubmissionHarness::new(Selection::Single(Some(submission_choice("", 1))));
        view.prefix = "";
        view.required = true;
        view
    });
    draw(cx);
    submit_selection(&view, cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.submissions.len(), 1);
        assert_eq!(
            view.submissions[0].values.get("choice"),
            Some(&crate::FormValue::Text("".into()))
        );
        let field = view.field_state.borrow();
        let field = field.as_ref().unwrap();
        assert!(
            field.filled,
            "a present typed value determines the native field's filled state"
        );
        assert!(!field.invalid());
    });
}

#[gpui::test]
fn empty_item_text_preserves_registered_accessibility_typeahead_and_pointer_selection(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.empty_item_text = true;
        view.align_with_trigger = false;
        view
    });
    activate_accessibility(cx);
    click(cx, "select-trigger");
    let tree = accessibility_tree(cx);
    let labels = tree
        .nodes
        .values()
        .filter(|node| node.aria.role == "ListBoxOption")
        .map(|node| node.aria.label.clone().expect("registered option label"))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        labels,
        ["Gala", "Granny Smith", "Fuji", "Golden Delicious"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    );
    view.read_with(cx, |view, _| {
        let measurements = view.measurements.borrow();
        for label in ["Gala", "Granny Smith", "Fuji", "Golden Delicious"] {
            let measurement = &measurements[&format!("item:{label}")];
            assert!(measurement.window_bounds.get().is_some());
            assert!(measurement.layout_id.get().is_some());
        }
    });
    key(cx, "f");
    assert!(view.read_with(cx, |view, _| {
        view.observed_item_states.borrow()[&2].highlighted
    }));
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    click(cx, "select-trigger");
    click(cx, "option-0");
    assert_eq!(
        view.read_with(cx, |view, _| view.value_requests.last().cloned()),
        Some((Selection::Single(Some(0)), SelectValueChangeReason::Pointer))
    );
}

#[gpui::test]
fn decorative_parts_hide_inline_cached_and_deferred_ax_nodes_without_blocking_selection(
    cx: &mut TestAppContext,
) {
    for placement in [
        DecorationPlacement::Inline,
        DecorationPlacement::Cached,
        DecorationPlacement::Deferred,
    ] {
        let icon_phases = Rc::new(Cell::new([0; 3]));
        let indicator_phases = Rc::new(Cell::new([0; 3]));
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Harness::new();
            view.selected = Selection::Single(Some(2));
            view.align_with_trigger = false;
            view.decorations = Some(DecorationSetup {
                keep_mounted: false,
                icon: cx.new(|_| DecorationProbe {
                    lifetime: None,
                    selector: "decorative-icon",
                    label: "Hidden icon label",
                    phases: icon_phases.clone(),
                }),
                indicator: cx.new(|_| DecorationProbe {
                    lifetime: None,
                    selector: "decorative-indicator",
                    label: "Hidden indicator label",
                    phases: indicator_phases.clone(),
                }),
                placement,
            });
            view
        });
        activate_accessibility(cx);
        click(cx, "decorative-icon");
        assert!(view.read_with(cx, |view, _| view.open));
        for _ in 0..2 {
            draw(cx);
            let tree = accessibility_tree(cx);
            assert!(tree.nodes.values().all(|node| !matches!(
                node.aria.label.as_deref(),
                Some("Hidden icon label" | "Hidden indicator label")
            )));
            assert!(tree.nodes.values().any(|node| node.aria.role == "ComboBox"
                && node.aria.label.as_deref() == Some("Fruit")
                && node.aria.value.as_deref() == Some("Fuji")));
            assert!(
                tree.nodes
                    .values()
                    .any(|node| node.aria.role == "ListBoxOption"
                        && node.aria.label.as_deref() == Some("Fuji")
                        && node.aria.selected == Some(true))
            );
        }
        assert!(icon_phases.get().into_iter().all(|count| count > 0));
        assert!(indicator_phases.get().into_iter().all(|count| count > 0));
        click(cx, "decorative-indicator");
        assert!(!view.read_with(cx, |view, _| view.open));
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(Some(2))
        );
        click(cx, "decorative-icon");
        click(cx, "option-0");
        assert_eq!(
            view.read_with(cx, |view, _| view.value_requests.last().cloned()),
            Some((Selection::Single(Some(0)), SelectValueChangeReason::Pointer))
        );
    }
}

#[derive(Clone, Copy)]
enum MisplacedItemPart {
    Text,
    Indicator,
}
struct TriggerItemPartHarness {
    part: MisplacedItemPart,
}
impl Render for TriggerItemPartHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let part = match self.part {
            MisplacedItemPart::Text => SelectItemText::new().into_any_element(),
            MisplacedItemPart::Indicator => crate::SelectItemIndicator::new().into_any_element(),
        };
        Select::new("selected-root", Selection::Single(Some(1u8)), false)
            .trigger(SelectTrigger::new("trigger").child(part))
            .item(SelectItem::new("one", 1, "Registered one"))
    }
}
#[gpui::test]
#[should_panic(expected = "SelectItemText must belong to a SelectItem")]
fn item_text_rejects_a_selected_trigger_without_an_item_scope(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| TriggerItemPartHarness {
        part: MisplacedItemPart::Text,
    });
    draw(cx);
}
#[gpui::test]
#[should_panic(expected = "SelectItemIndicator must belong to a SelectItem")]
fn item_indicator_rejects_a_selected_trigger_without_an_item_scope(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| TriggerItemPartHarness {
        part: MisplacedItemPart::Indicator,
    });
    draw(cx);
}

#[derive(IntoElement)]
struct NearestItemProbe {
    key: &'static str,
    observed: Rc<RefCell<BTreeMap<&'static str, TextContext>>>,
}
impl RenderOnce for NearestItemProbe {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let context = &window
            .element_context::<ItemTextContext>()
            .expect("nearest real item scope")
            .0;
        self.observed.borrow_mut().insert(self.key, context.clone());
        let key = self.key;
        div()
            .flex()
            .items_start()
            .child(SelectItemText::new())
            .child(
                crate::SelectItemIndicator::new().child(
                    div()
                        .size(px(10.))
                        .debug_selector(move || format!("{key}-indicator").into()),
                ),
            )
    }
}
struct NearestItemHarness {
    inner_selected: bool,
    observed: Rc<RefCell<BTreeMap<&'static str, TextContext>>>,
}
impl Render for NearestItemHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let inner = Select::new(
            "inner-select",
            Selection::Single(self.inner_selected.then_some(2u16)),
            true,
        )
        .modality(PopupModality::NonModal)
        .positioner(SelectPositioner::new().align_item_with_trigger(false))
        .popup(SelectPopup::new("inner-popup").w(px(180.)))
        .trigger(
            SelectTrigger::new("inner-trigger")
                .w(px(180.))
                .h(px(32.))
                .child(NearestItemProbe {
                    key: "inner-trigger",
                    observed: self.observed.clone(),
                }),
        )
        .item(
            SelectItem::new("inner-two", 2, "Inner two")
                .h(px(32.))
                .child(NearestItemProbe {
                    key: "inner-item",
                    observed: self.observed.clone(),
                }),
        );
        Select::new("outer-select", Selection::Single(Some(1u8)), true)
            .modality(PopupModality::NonModal)
            .positioner(SelectPositioner::new().align_item_with_trigger(false))
            .popup(SelectPopup::new("outer-popup").w(px(240.)))
            .trigger(
                SelectTrigger::new("outer-trigger")
                    .w(px(240.))
                    .h(px(32.))
                    .child("Outer trigger"),
            )
            .item(
                SelectItem::new("outer-one", 1, "Outer one")
                    .h(px(64.))
                    .child(inner),
            )
    }
}
#[gpui::test]
fn nested_select_item_parts_inherit_the_nearest_item_without_a_root_owner_barrier(
    cx: &mut TestAppContext,
) {
    let observed = Rc::new(RefCell::new(BTreeMap::new()));
    let (view, cx) = cx.add_window_view(|_, _| NearestItemHarness {
        inner_selected: false,
        observed: observed.clone(),
    });
    for selected in [false, true] {
        view.update(cx, |view, cx| {
            view.inner_selected = selected;
            cx.notify();
        });
        draw(cx);
        let records = observed.borrow();
        let inherited = &records["inner-trigger"];
        let shadowed = &records["inner-item"];
        assert_eq!(inherited.text.as_deref(), Some("Outer one"));
        assert!(inherited.selected);
        assert_eq!(shadowed.text.as_deref(), Some("Inner two"));
        assert_eq!(shadowed.selected, selected);
        assert!(!Rc::ptr_eq(&inherited.measurement, &shadowed.measurement));
        for context in [inherited, shadowed] {
            assert!(context.measurement.layout_id.get().is_some());
            assert!(context.measurement.window_bounds.get().is_some());
        }
        assert!(cx.debug_bounds("inner-trigger-indicator").is_some());
        assert_eq!(cx.debug_bounds("inner-item-indicator").is_some(), selected);
    }
}

#[gpui::test]
fn group_caption_updates_and_removal_keep_names_hidden_content_and_option_input_consistent(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.grouped = true;
        view.align_with_trigger = false;
        view
    });
    activate_accessibility(cx);
    click(cx, "select-trigger");
    for (content, text) in [
        (GroupCaptionContent::Default, "Favourites"),
        (GroupCaptionContent::Rich, "Renamed favourites"),
        (GroupCaptionContent::Empty, "Renamed favourites"),
        (GroupCaptionContent::Removed, "Renamed favourites"),
        (GroupCaptionContent::Default, "Restored favourites"),
    ] {
        view.update(cx, |view, cx| {
            view.group_caption = content;
            view.group_caption_text = text.into();
            cx.notify();
        });
        draw(cx);
        let tree = accessibility_tree(cx);
        let groups: Vec<_> = tree
            .nodes
            .values()
            .filter(|node| node.aria.role == "Group")
            .collect();
        assert!(groups.iter().all(|node| node.aria.labelled_by.is_empty()));
        assert!(
            groups
                .iter()
                .any(|node| node.aria.label.as_deref() == Some("Other fruit"))
        );
        if matches!(content, GroupCaptionContent::Removed) {
            assert!(groups.iter().any(|node| node.aria.label.is_none()));
            assert!(
                groups
                    .iter()
                    .all(|node| node.aria.label.as_deref() != Some(text))
            );
        } else {
            assert!(
                groups
                    .iter()
                    .any(|node| node.aria.label.as_deref() == Some(text))
            );
        }
        assert!(tree.nodes.values().all(|node| !(node.aria.role == "Label"
            && matches!(
                node.aria.value.as_deref(),
                Some(
                    "Favourites"
                        | "Renamed favourites"
                        | "Restored favourites"
                        | "Other fruit"
                        | "Visual caption only"
                )
            ))));
        assert_eq!(
            cx.debug_bounds("group-caption").is_some(),
            !matches!(content, GroupCaptionContent::Removed)
        );
        let rich = cx.debug_bounds("rich-group-caption");
        assert_eq!(rich.is_some(), matches!(content, GroupCaptionContent::Rich));
        if let Some(bounds) = rich {
            assert_eq!(bounds.size, gpui::size(px(37.), px(19.)));
        }
    }
    key(cx, "f");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    click(cx, "select-trigger");
    click(cx, "option-0");
    assert_eq!(
        view.read_with(cx, |view, _| view.value_requests.last().cloned()),
        Some((Selection::Single(Some(0)), SelectValueChangeReason::Pointer))
    );
}

#[gpui::test]
fn indicator_keep_mounted_preserves_real_keyed_child_state_across_multiple_toggles(
    cx: &mut TestAppContext,
) {
    for keep_mounted in [false, true] {
        let lifetime = Rc::new(DecorationLifetime {
            initializations: Cell::new(0),
            identity: Cell::new(None),
            alive: RefCell::new(None),
        });
        let phases = Rc::new(Cell::new([0; 3]));
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Harness::new();
            view.selected = Selection::Multiple(vec![2]);
            view.align_with_trigger = false;
            view.decorations = Some(DecorationSetup {
                keep_mounted,
                placement: DecorationPlacement::Inline,
                icon: cx.new(|_| DecorationProbe {
                    lifetime: None,
                    selector: "decorative-icon",
                    label: "Hidden icon label",
                    phases: Rc::new(Cell::new([0; 3])),
                }),
                indicator: cx.new(|_| DecorationProbe {
                    lifetime: Some(lifetime.clone()),
                    selector: "decorative-indicator",
                    label: "Hidden indicator label",
                    phases: phases.clone(),
                }),
            });
            view
        });
        activate_accessibility(cx);
        click(cx, "decorative-icon");
        let initial = lifetime
            .identity
            .get()
            .expect("mounted child owns keyed state");
        assert_eq!(lifetime.initializations.get(), 1);
        let before = phases.get();
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Multiple(vec![])
        );
        assert!(view.read_with(cx, |view, _| view.open));
        let alive = lifetime
            .alive
            .borrow()
            .as_ref()
            .unwrap()
            .upgrade()
            .is_some();
        assert_eq!(
            alive, keep_mounted,
            "the keyed child state, not the caller-owned probe view, determines lifetime"
        );
        assert_eq!(
            cx.debug_bounds("decorative-indicator").is_some(),
            keep_mounted
        );
        if keep_mounted {
            assert_eq!(lifetime.identity.get(), Some(initial));
            assert!(
                phases
                    .get()
                    .into_iter()
                    .zip(before)
                    .all(|(after, before)| after > before)
            );
        }
        let tree = accessibility_tree(cx);
        assert!(
            tree.nodes
                .values()
                .all(|node| node.aria.value.as_deref() != Some("Hidden indicator label"))
        );
        assert!(
            tree.nodes
                .values()
                .any(|node| node.aria.role == "ListBoxOption"
                    && node.aria.label.as_deref() == Some("Fuji")
                    && node.aria.selected == Some(false))
        );
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Multiple(vec![2])
        );
        assert_eq!(
            lifetime.initializations.get(),
            if keep_mounted { 1 } else { 2 }
        );
        assert_eq!(lifetime.identity.get() == Some(initial), keep_mounted);
        assert!(cx.debug_bounds("decorative-indicator").is_some());
    }
}

#[gpui::test]
fn trigger_local_disabled_blocks_pointer_keyboard_accessibility_and_field_focus_until_reenabled(
    cx: &mut TestAppContext,
) {
    bind_fixture_tab_keys(cx);
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.field = true;
        view
    });
    cx.update(|window, _| window.activate_window());
    activate_accessibility(cx);
    click_field_label(cx);
    let trigger_focus = cx.update(|window, cx| window.focused(cx).expect("enabled trigger focus"));
    view.update(cx, |view, cx| {
        view.trigger_disabled = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "after-content");
    click(cx, "select-trigger");
    assert!(
        !view.read_with(cx, |view, _| view.open),
        "disabled trigger must not open from pointer input"
    );
    let tree = accessibility_tree(cx);
    let trigger = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "ComboBox")
        .unwrap();
    accessible_click(cx, trigger);
    assert!(view.read_with(cx, |view, _| view.open_requests.is_empty()));
    click(cx, "after-content");
    cx.update(|window, cx| window.focus_prev(cx));
    draw(cx);
    key(cx, "tab");
    cx.update(|window, cx| {
        assert!(
            view.read(cx)
                .after_focus
                .as_ref()
                .unwrap()
                .is_focused(window)
        )
    });
    click_field_label(cx);
    cx.update(|window, _| {
        assert!(
            !trigger_focus.is_focused(window),
            "the label must not focus its disabled trigger"
        )
    });
    view.update(cx, |view, cx| {
        view.trigger_disabled = false;
        cx.notify();
    });
    draw(cx);
    click_field_label(cx);
    assert!(view.read_with(cx, |view, _| view.field_focused));
    view.update(cx, |view, cx| {
        view.trigger_disabled = true;
        cx.notify();
    });
    draw(cx);
    for input in ["down", "enter", "space", "f"] {
        key(cx, input);
    }
    assert!(view.read_with(cx, |view, _| view.open_requests.is_empty()
        && view.value_requests.is_empty()));
    view.update(cx, |view, cx| {
        view.trigger_disabled = false;
        cx.notify();
    });
    draw(cx);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(0))
    );
    cx.update(|window, _| {
        assert!(
            trigger_focus.is_focused(window),
            "an eligible trigger receives ordinary return focus"
        )
    });
    view.update(cx, |view, cx| {
        view.focus_on_change = view.after_focus.clone();
        cx.notify();
    });
    draw(cx);
    key(cx, "down");
    key(cx, "end");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(3))
    );
    cx.update(|window, cx| {
        assert!(
            view.read(cx)
                .after_focus
                .as_ref()
                .unwrap()
                .is_focused(window),
            "the selection callback's explicit external focus must survive close"
        )
    });
}

#[gpui::test]
fn trigger_local_disabled_keeps_forced_open_items_and_named_submission_independent(
    cx: &mut TestAppContext,
) {
    for (root_disabled, field_disabled) in [(false, false), (true, false), (false, true)] {
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut view =
                SubmissionHarness::new(Selection::Single(Some(submission_choice("alpha", 1))));
            view.disabled = root_disabled;
            view.field_disabled = field_disabled;
            view.trigger_disabled = true;
            view
        });
        cx.update(|window, _| window.activate_window());
        activate_accessibility(cx);
        submit_selection(&view, cx);
        let disabled = root_disabled || field_disabled;
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.field_state.borrow().as_ref().unwrap().disabled,
                disabled
            );
            assert_eq!(
                view.submissions
                    .last()
                    .unwrap()
                    .values
                    .get("choice")
                    .cloned(),
                if disabled {
                    None
                } else {
                    Some(crate::FormValue::Text("wire:alpha".into()))
                }
            );
        });
        let trigger_focus = if disabled {
            None
        } else {
            view.update(cx, |view, cx| {
                view.trigger_disabled = false;
                cx.notify();
            });
            draw(cx);
            cx.update(|window, cx| {
                window.focus_next(cx);
                window.focused(cx)
            })
        };
        view.update(cx, |view, cx| {
            view.trigger_disabled = true;
            view.open = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "down");
        key(cx, "enter");
        if disabled {
            assert!(view.read_with(cx, |view, _| view.requested.is_empty()));
            view.update(cx, |view, cx| {
                view.trigger_disabled = false;
                view.open = false;
                cx.notify();
            });
            draw(cx);
            click(cx, "submission-trigger");
            let tree = accessibility_tree(cx);
            let trigger = tree
                .nodes
                .values()
                .find(|node| node.aria.role == "ComboBox")
                .unwrap();
            accessible_click(cx, trigger);
            assert!(!view.read_with(cx, |view, _| view.open));
            continue;
        }
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(Some(submission_choice("beta", 2)))
        );
        cx.update(|window, _| {
            assert!(
                !trigger_focus.as_ref().unwrap().is_focused(window),
                "accepted close must not newly focus the disabled trigger"
            )
        });
        view.update(cx, |view, cx| {
            view.open = true;
            cx.notify();
        });
        draw(cx);
        click(cx, "submission-alpha");
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(Some(submission_choice("alpha", 1)))
        );
        view.update(cx, |view, cx| {
            view.open = true;
            cx.notify();
        });
        draw(cx);
        let tree = accessibility_tree(cx);
        let option = tree
            .nodes
            .values()
            .find(|node| {
                node.aria.role == "ListBoxOption"
                    && node.aria.selected == Some(false)
                    && node.aria.label.as_deref() == Some("Human-readable label")
            })
            .unwrap();
        let requests = view.read_with(cx, |view, _| view.requested.len());
        accessible_click(cx, option);
        assert_eq!(
            view.read_with(cx, |view, _| view.requested.len()),
            requests + 1
        );
    }
}

#[derive(Clone, Debug, PartialEq)]
struct ComparisonChoice {
    id: u8,
    code: u8,
    revision: u8,
}
fn comparison_choice(id: u8, code: u8, revision: u8) -> ComparisonChoice {
    ComparisonChoice { id, code, revision }
}
#[derive(Clone, Copy)]
enum ComparisonKey {
    Id,
    Code,
}
struct ComparisonCacheProbe {
    snapshots: Rc<RefCell<Vec<Rc<Selection<ComparisonChoice>>>>>,
    prepainted: Rc<RefCell<Option<Rc<Selection<ComparisonChoice>>>>>,
    painted: Rc<RefCell<Option<Rc<Selection<ComparisonChoice>>>>>,
    retained: u32,
}
impl Render for ComparisonCacheProbe {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let snapshot = window
            .element_context::<ValueContext<ComparisonChoice>>()
            .expect("real typed value scope")
            .value
            .clone();
        self.snapshots.borrow_mut().push(snapshot);
        let before = self.prepainted.clone();
        let after = self.painted.clone();
        gpui::canvas(
            move |_, window, _| {
                *before.borrow_mut() = Some(
                    window
                        .element_context::<ValueContext<ComparisonChoice>>()
                        .expect("prepaint raw snapshot")
                        .value
                        .clone(),
                )
            },
            move |_, _, window, _| {
                *after.borrow_mut() = Some(
                    window
                        .element_context::<ValueContext<ComparisonChoice>>()
                        .expect("paint raw snapshot")
                        .value
                        .clone(),
                )
            },
        )
        .w(px(64.))
        .h(px(20.))
    }
}
struct ComparisonHarness {
    selected: Selection<ComparisonChoice>,
    key: ComparisonKey,
    open: bool,
    reject: bool,
    wrapped: bool,
    requested: Vec<Selection<ComparisonChoice>>,
    compared: Rc<RefCell<Vec<(ComparisonChoice, ComparisonChoice)>>>,
    displayed: Rc<RefCell<Vec<Selection<ComparisonChoice>>>>,
    validated: Rc<RefCell<Vec<Selection<ComparisonChoice>>>>,
    state: Rc<RefCell<Option<crate::FieldState>>>,
    form_actions: crate::FormActions,
    field_actions: FieldActions,
    submissions: Vec<crate::FormSubmission>,
    errors: crate::FormErrors,
    probe: Option<Entity<ComparisonCacheProbe>>,
    placement: DecorationPlacement,
}
impl ComparisonHarness {
    fn new(selected: Selection<ComparisonChoice>) -> Self {
        Self {
            selected,
            key: ComparisonKey::Id,
            open: false,
            reject: false,
            wrapped: false,
            requested: Vec::new(),
            compared: Rc::new(RefCell::new(Vec::new())),
            displayed: Rc::new(RefCell::new(Vec::new())),
            validated: Rc::new(RefCell::new(Vec::new())),
            state: Rc::new(RefCell::new(None)),
            form_actions: crate::FormActions::new(),
            field_actions: FieldActions::new(),
            submissions: Vec::new(),
            errors: crate::FormErrors::default(),
            probe: None,
            placement: DecorationPlacement::Inline,
        }
    }
    fn field_state(&self) -> crate::FieldState {
        self.state
            .borrow()
            .as_ref()
            .expect("published comparison field state")
            .clone()
    }
}
fn comparison_projection(selected: &Selection<ComparisonChoice>) -> crate::FormValue {
    let encode = |value: &ComparisonChoice| {
        crate::FormValue::Text(format!("{}:{}:{}", value.id, value.code, value.revision).into())
    };
    match selected {
        Selection::Single(None) => crate::FormValue::Empty,
        Selection::Single(Some(value)) => encode(value),
        Selection::Multiple(values) => crate::FormValue::List(values.iter().map(encode).collect()),
    }
}
impl Render for ComparisonHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let displayed = self.displayed.clone();
        let probe = self.probe.clone();
        let placement = self.placement;
        let value =
            SelectValue::new("Choose").render_value::<ComparisonChoice, _>(move |selected| {
                displayed.borrow_mut().push(selected.clone());
                match probe {
                    None => div().w(px(64.)).h(px(20.)).into_any_element(),
                    Some(probe) => match placement {
                        DecorationPlacement::Inline => probe.into_any_element(),
                        DecorationPlacement::Cached => probe
                            .cached(StyleRefinement::default().w(px(64.)).h(px(20.)))
                            .into_any_element(),
                        DecorationPlacement::Deferred => gpui::deferred(
                            probe.cached(StyleRefinement::default().w(px(64.)).h(px(20.))),
                        )
                        .into_any_element(),
                    },
                }
            });
        let mut trigger = SelectTrigger::new("comparison-trigger")
            .w(px(220.))
            .h(px(32.))
            .child(value);
        trigger.control.element = trigger
            .control
            .element
            .debug_selector(|| "comparison-trigger".into());
        let key = self.key;
        let compared = self.compared.clone();
        let weak_open = cx.weak_entity();
        let weak_value = cx.weak_entity();
        let select = Select::new("comparison-select", self.selected.clone(), self.open)
            .is_item_equal_to_value(move |item, value| {
                compared.borrow_mut().push((item.clone(), value.clone()));
                match key {
                    ComparisonKey::Id => item.id == value.id,
                    ComparisonKey::Code => item.code == value.code,
                }
            })
            .accessibility_label("Comparison")
            .trigger(trigger)
            .positioner(SelectPositioner::new().align_item_with_trigger(false))
            .popup(SelectPopup::new("comparison-popup").w(px(220.)))
            .on_open_change(move |open, _, _, cx| {
                weak_open
                    .update(cx, |view, cx| {
                        view.open = open;
                        cx.notify();
                    })
                    .expect("comparison fixture mounted");
            })
            .on_value_change(move |selected, _, _, cx| {
                weak_value
                    .update(cx, |view, cx| {
                        view.requested.push(selected.clone());
                        if !view.reject {
                            view.selected = selected.clone();
                        }
                        cx.notify();
                    })
                    .expect("comparison fixture mounted");
            })
            .item(
                SelectItem::new("alpha", comparison_choice(1, 10, 10), "Alpha")
                    .h(px(32.))
                    .child(SelectItemText::new()),
            )
            .item(
                SelectItem::new("beta", comparison_choice(2, 20, 20), "Beta")
                    .h(px(32.))
                    .child(SelectItemText::new()),
            );
        let validated = self.validated.clone();
        let state = self.state.clone();
        let field = Field::new("comparison-field", select)
            .name_with("comparison", comparison_projection)
            .actions(&self.field_actions)
            .validation_mode(FieldValidationMode::OnChange)
            .validate(move |selected| {
                validated.borrow_mut().push(selected.clone());
                Vec::new()
            })
            .on_state_change(move |state_value, _, _| {
                *state.borrow_mut() = Some(state_value.clone())
            });
        let field = if self.wrapped {
            crate::FieldControlItem::Field(field).into_any_element()
        } else {
            field.into_any_element()
        };
        crate::Form::new("comparison-form")
            .actions(&self.form_actions)
            .errors(&self.errors)
            .child(field)
            .on_submit(
                cx.listener(|view, submission: &crate::FormSubmission, _, cx| {
                    view.submissions.push(submission.clone());
                    cx.notify();
                }),
            )
    }
}
fn submit_comparison(view: &Entity<ComparisonHarness>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| view.read(cx).form_actions.submit(window));
    draw(cx);
}
fn comparison_accessible_value(cx: &mut VisualTestContext) -> Option<String> {
    accessibility_tree(cx)
        .nodes
        .into_values()
        .find(|node| node.aria.role == "ComboBox")
        .expect("comparison combobox")
        .aria
        .value
}
#[gpui::test]
fn comparison_matches_registered_items_without_replacing_single_raw_metadata(
    cx: &mut TestAppContext,
) {
    let raw = comparison_choice(1, 20, 1);
    let (view, cx) =
        cx.add_window_view(|_, _| ComparisonHarness::new(Selection::Single(Some(raw.clone()))));
    activate_accessibility(cx);
    assert_eq!(comparison_accessible_value(cx).as_deref(), Some("Alpha"));
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.displayed.borrow().last(),
            Some(&Selection::Single(Some(raw.clone())))
        );
        assert!(!view.field_state().dirty);
        let calls = view.compared.borrow();
        assert!(
            calls
                .iter()
                .any(|(item, value)| item.revision == 10 && value.revision == 1)
        );
        assert!(
            !calls
                .iter()
                .any(|(item, value)| item.revision == 1 && value.revision == 10)
        );
    });
    click(cx, "comparison-trigger");
    let tree = accessibility_tree(cx);
    assert!(tree.nodes.values().any(
        |node| node.aria.label.as_deref() == Some("Alpha") && node.aria.selected == Some(true)
    ));
    key(cx, "enter");
    let registered = Selection::Single(Some(comparison_choice(1, 10, 10)));
    view.read_with(cx, |view, _| {
        assert_eq!(view.selected, registered);
        assert_eq!(view.requested.last(), Some(&registered));
        assert_eq!(view.displayed.borrow().last(), Some(&registered));
        assert_eq!(view.validated.borrow().last(), Some(&registered));
        assert!(
            view.field_state().dirty,
            "single dirty remains raw PartialEq"
        );
    });
    let requests = view.read_with(cx, |view, _| view.requested.len());
    key(cx, "a");
    assert_eq!(
        view.read_with(cx, |view, _| view.requested.len()),
        requests,
        "raw-identical requests retain the existing native suppression policy"
    );
}
#[gpui::test]
fn comparison_multiple_preserves_order_dirty_raw_validation_projection_and_reset(
    cx: &mut TestAppContext,
) {
    let alpha = comparison_choice(1, 20, 1);
    let beta = comparison_choice(2, 10, 2);
    let initial = Selection::Multiple(vec![beta.clone(), alpha]);
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = ComparisonHarness::new(initial.clone());
        view.wrapped = true;
        view
    });
    activate_accessibility(cx);
    assert_eq!(
        comparison_accessible_value(cx).as_deref(),
        Some("Beta, Alpha")
    );
    submit_comparison(&view, cx);
    assert_eq!(
        view.read_with(cx, |view, _| view
            .submissions
            .last()
            .unwrap()
            .values
            .get("comparison")
            .cloned()),
        Some(comparison_projection(&initial))
    );
    click(cx, "comparison-trigger");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Multiple(vec![beta.clone()]),
        "the first selected item in rendered order is Alpha, despite controlled order"
    );
    key(cx, "enter");
    let restored = Selection::Multiple(vec![beta.clone(), comparison_choice(1, 10, 10)]);
    view.read_with(cx, |view, _| {
        assert_eq!(view.selected, restored);
        assert!(
            !view.field_state().dirty,
            "same identities in the initial order clear dirty through FieldControlItem"
        );
        assert_eq!(view.validated.borrow().last(), Some(&restored));
    });
    submit_comparison(&view, cx);
    assert_eq!(
        view.read_with(cx, |view, _| view
            .submissions
            .last()
            .unwrap()
            .values
            .get("comparison")
            .cloned()),
        Some(comparison_projection(&restored))
    );
    view.update(cx, |view, cx| {
        view.selected = Selection::Multiple(vec![comparison_choice(1, 10, 10), beta.clone()]);
        cx.notify();
    });
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.field_state().dirty));
    cx.update(|window, cx| view.read(cx).field_actions.reset(window));
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.field_state().dirty));
    let changed = Selection::Multiple(vec![comparison_choice(1, 10, 77), beta]);
    view.update(cx, |view, cx| {
        view.selected = changed.clone();
        cx.notify();
    });
    draw(cx);
    view.read_with(cx, |view, _| {
        assert!(!view.field_state().dirty);
        assert_eq!(
            view.validated.borrow().last(),
            Some(&changed),
            "comparer-equivalent metadata changes still revalidate raw values"
        );
    });
    view.update(cx, |view, cx| {
        view.compared.borrow_mut().clear();
        view.selected = Selection::Multiple(Vec::new());
        cx.notify();
    });
    draw(cx);
    assert!(
        view.read_with(cx, |view, _| view.compared.borrow().is_empty()),
        "an empty selection does not pass a list or sentinel to the item comparer"
    );
}
#[gpui::test]
fn comparison_dynamic_matcher_keeps_cached_deferred_raw_snapshots_and_rejected_requests(
    cx: &mut TestAppContext,
) {
    for placement in [DecorationPlacement::Cached, DecorationPlacement::Deferred] {
        let snapshots = Rc::new(RefCell::new(Vec::new()));
        let prepainted = Rc::new(RefCell::new(None));
        let painted = Rc::new(RefCell::new(None));
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view =
                ComparisonHarness::new(Selection::Single(Some(comparison_choice(1, 20, 1))));
            view.placement = placement;
            view.probe = Some(cx.new(|_| ComparisonCacheProbe {
                snapshots: snapshots.clone(),
                prepainted: prepainted.clone(),
                painted: painted.clone(),
                retained: 42,
            }));
            view
        });
        activate_accessibility(cx);
        view.update(cx, |view, cx| {
            view.selected = Selection::Single(Some(comparison_choice(1, 20, 2)));
            cx.notify();
        });
        draw(cx);
        let accepted = view.read_with(cx, |view, _| view.selected.clone());
        assert_eq!(snapshots.borrow().last().unwrap().as_ref(), &accepted);
        assert_eq!(prepainted.borrow().as_ref().unwrap().as_ref(), &accepted);
        assert!(Rc::ptr_eq(
            prepainted.borrow().as_ref().unwrap(),
            painted.borrow().as_ref().unwrap()
        ));
        let validations = view.read_with(cx, |view, _| view.validated.borrow().len());
        view.update(cx, |view, cx| {
            view.key = ComparisonKey::Code;
            view.reject = true;
            view.errors = crate::FormErrors::new(vec![crate::FormError::new(
                "comparison",
                "Server rejection",
            )]);
            cx.notify();
        });
        draw(cx);
        assert_eq!(comparison_accessible_value(cx).as_deref(), Some("Beta"));
        assert_eq!(snapshots.borrow().last().unwrap().as_ref(), &accepted);
        assert_eq!(
            view.read_with(cx, |view, _| view.validated.borrow().len()),
            validations
        );
        assert!(view.read_with(cx, |view, _| view.field_state().invalid()));
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        key(cx, "a");
        view.read_with(cx, |view, _| {
            assert_eq!(view.selected, accepted);
            assert_eq!(
                view.requested.last(),
                Some(&Selection::Single(Some(comparison_choice(1, 10, 10))))
            );
            assert_eq!(view.validated.borrow().len(), validations);
            assert!(view.field_state().invalid());
        });
        view.update(cx, |view, cx| {
            view.reject = false;
            cx.notify();
        });
        draw(cx);
        key(cx, "a");
        let committed = Selection::Single(Some(comparison_choice(1, 10, 10)));
        view.read_with(cx, |view, cx| {
            assert_eq!(view.selected, committed);
            assert_eq!(view.displayed.borrow().last(), Some(&committed));
            assert_eq!(view.validated.borrow().last(), Some(&committed));
            assert!(
                !view.field_state().invalid(),
                "accepted raw changes clear server errors"
            );
            assert_eq!(view.probe.as_ref().unwrap().read(cx).retained, 42);
        });
        assert_eq!(snapshots.borrow().last().unwrap().as_ref(), &committed);
        assert_eq!(painted.borrow().as_ref().unwrap().as_ref(), &committed);
    }
}

mod ime_native_adapter_regressions {
    use super::*;
    use gpui::PlatformWindow as _;

    fn native<R>(
        cx: &mut VisualTestContext,
        inspect: impl FnOnce(Option<&mut gpui::PlatformInputHandler>) -> R,
    ) -> R {
        let handle = cx.update(|window, _| window.window_handle());
        let mut test_window = cx.cx.test_window(handle);
        let mut handler = test_window.take_input_handler();
        let result = inspect(handler.as_mut());
        if let Some(handler) = handler {
            test_window.set_input_handler(handler);
        }
        draw(cx);
        result
    }

    fn ime_labels() -> [SharedString; 4] {
        ["富岡".into(), "富士".into(), "富士山".into(), "Fuji".into()]
    }

    #[derive(Clone, Copy, Debug)]
    enum Completion {
        Replace,
        Unmark,
    }

    #[gpui::test]
    fn composition_commits_one_atomic_query_and_clears_the_utf16_document(cx: &mut TestAppContext) {
        for open in [false, true] {
            for completion in [Completion::Replace, Completion::Unmark] {
                let (view, cx) = cx.add_window_view(|_, _| {
                    let mut view = Harness::new();
                    view.ime_labels = Some(ime_labels());
                    view.align_with_trigger = false;
                    view.open = open;
                    view
                });
                cx.update(|window, _| window.activate_window());
                draw(cx);
                if !open {
                    focus_trigger(cx);
                }
                native(cx, |handler| {
                    let handler = handler.expect("eligible Select owns a native input adapter");
                    assert!(handler.query_accepts_focused_text_input());
                    assert!(handler.marked_text_range().is_none());
                    handler.replace_and_mark_text_in_range(None, "A🙂Z", Some(1..3));
                    assert_eq!(handler.marked_text_range(), Some(0..4));
                    assert_eq!(handler.selected_text_range(false).unwrap().range, 1..3);
                    handler.replace_and_mark_text_in_range(Some(1..3), "é🙂", Some(1..3));
                    assert_eq!(handler.marked_text_range(), Some(1..4));
                    assert_eq!(handler.selected_text_range(false).unwrap().range, 2..4);
                    let mut adjusted = None;
                    assert_eq!(
                        handler.text_for_range(0..5, &mut adjusted).as_deref(),
                        Some("Aé🙂Z")
                    );
                    assert_eq!(adjusted, Some(0..5));
                    assert!(handler.bounds_for_range(1..4).is_some());
                });
                let highlights = view.read_with(cx, |view, _| {
                    view.observed_item_states
                        .borrow()
                        .iter()
                        .map(|(id, state)| (*id, state.highlighted))
                        .collect::<BTreeMap<_, _>>()
                });
                // Artificial GPUI fallback events, not a real OS candidate-window test.
                for fallback in ["enter", "down", "escape", "f"] {
                    key(cx, fallback);
                }
                view.read_with(cx, |view, _| {
                    assert_eq!(view.open, open);
                    assert!(view.value_requests.is_empty());
                    assert!(view.open_requests.is_empty());
                    assert_eq!(view.selected, Selection::Single(None));
                    assert_eq!(
                        view.observed_item_states
                            .borrow()
                            .iter()
                            .map(|(id, state)| (*id, state.highlighted))
                            .collect::<BTreeMap<_, _>>(),
                        highlights
                    );
                });
                native(cx, |handler| {
                    let handler = handler.expect("composition adapter remains registered");
                    match completion {
                        Completion::Replace => handler.replace_text_in_range(Some(0..5), "富士"),
                        Completion::Unmark => {
                            handler.replace_and_mark_text_in_range(Some(0..5), "富士", Some(2..2));
                            handler.unmark_text();
                        }
                    }
                });
                view.read_with(cx, |view, _| {
                    assert_eq!(view.open, open);
                    assert!(view.open_requests.is_empty());
                    if open {
                        assert!(view.value_requests.is_empty());
                        assert_eq!(view.selected, Selection::Single(None));
                        assert!(
                            view.observed_item_states
                                .borrow()
                                .get(&2)
                                .unwrap()
                                .highlighted
                        );
                    } else {
                        // A scalar loop would first request 富岡, then 富士山.
                        assert_eq!(
                            view.value_requests,
                            vec![(
                                Selection::Single(Some(2)),
                                SelectValueChangeReason::Typeahead
                            )]
                        );
                        assert_eq!(view.selected, Selection::Single(Some(2)));
                    }
                });
                let requests = view.read_with(cx, |view, _| view.value_requests.len());
                native(cx, |handler| {
                    let handler = handler.expect("current focused Select adapter");
                    assert!(handler.marked_text_range().is_none());
                    assert_eq!(handler.selected_text_range(false).unwrap().range, 0..0);
                    let mut adjusted = None;
                    assert_eq!(
                        handler.text_for_range(0..0, &mut adjusted).as_deref(),
                        Some("")
                    );
                    handler.unmark_text();
                });
                assert_eq!(
                    view.read_with(cx, |view, _| view.value_requests.len()),
                    requests,
                    "unmark without marked text must not commit again: {open:?}/{completion:?}"
                );
                if open {
                    key(cx, "enter");
                    assert_eq!(
                        view.read_with(cx, |view, _| view.selected.clone()),
                        Selection::Single(Some(2))
                    );
                    assert!(!view.read_with(cx, |view, _| view.open));
                }
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Mode {
        Closed,
        Open,
        ReadOnlyClosed,
        ReadOnlyOpen,
        MultipleClosed,
        MultipleOpen,
        DisabledClosed,
        DisabledOpen,
        TriggerDisabledClosed,
        TriggerDisabledOpen,
        RejectedClosed,
    }

    #[gpui::test]
    fn native_commit_preserves_select_modes_disabled_skip_and_controlled_rejection(
        cx: &mut TestAppContext,
    ) {
        for mode in [
            Mode::Closed,
            Mode::Open,
            Mode::ReadOnlyClosed,
            Mode::ReadOnlyOpen,
            Mode::MultipleClosed,
            Mode::MultipleOpen,
            Mode::DisabledClosed,
            Mode::DisabledOpen,
            Mode::TriggerDisabledClosed,
            Mode::TriggerDisabledOpen,
            Mode::RejectedClosed,
        ] {
            let (view, cx) = cx.add_window_view(|_, _| {
                let mut view = Harness::new();
                view.ime_labels = Some(ime_labels());
                view.align_with_trigger = false;
                view
            });
            cx.update(|window, _| window.activate_window());
            draw(cx);
            focus_trigger(cx);
            view.update(cx, |view, cx| {
                view.open = matches!(
                    mode,
                    Mode::Open
                        | Mode::ReadOnlyOpen
                        | Mode::MultipleOpen
                        | Mode::DisabledOpen
                        | Mode::TriggerDisabledOpen
                );
                view.read_only = matches!(mode, Mode::ReadOnlyClosed | Mode::ReadOnlyOpen);
                view.disabled = matches!(mode, Mode::DisabledClosed | Mode::DisabledOpen);
                view.trigger_disabled = matches!(
                    mode,
                    Mode::TriggerDisabledClosed | Mode::TriggerDisabledOpen
                );
                view.reject_value = matches!(mode, Mode::RejectedClosed);
                if matches!(mode, Mode::MultipleClosed | Mode::MultipleOpen) {
                    view.selected = Selection::Multiple(vec![0]);
                }
                cx.notify();
            });
            draw(cx);
            let before = view.read_with(cx, |view, _| view.selected.clone());
            let accepts = native(cx, |handler| {
                if let Some(handler) = handler {
                    let accepts = handler.query_accepts_focused_text_input();
                    // A stale adapter must also guard a late platform callback.
                    handler.replace_text_in_range(None, "富士");
                    accepts
                } else {
                    false
                }
            });
            let expected_accepts = matches!(
                mode,
                Mode::Closed
                    | Mode::Open
                    | Mode::ReadOnlyOpen
                    | Mode::MultipleOpen
                    | Mode::TriggerDisabledOpen
                    | Mode::RejectedClosed
            );
            assert_eq!(accepts, expected_accepts, "{mode:?}");
            view.read_with(cx, |view, _| {
                assert!(view.open_requests.is_empty(), "{mode:?}");
                assert_eq!(
                    view.open,
                    matches!(
                        mode,
                        Mode::Open
                            | Mode::ReadOnlyOpen
                            | Mode::MultipleOpen
                            | Mode::DisabledOpen
                            | Mode::TriggerDisabledOpen
                    )
                );
                match mode {
                    Mode::Closed => {
                        assert_eq!(view.selected, Selection::Single(Some(2)));
                        assert_eq!(
                            view.value_requests,
                            vec![(
                                Selection::Single(Some(2)),
                                SelectValueChangeReason::Typeahead
                            )]
                        );
                    }
                    Mode::RejectedClosed => {
                        assert_eq!(view.selected, before);
                        assert_eq!(
                            view.value_requests,
                            vec![(
                                Selection::Single(Some(2)),
                                SelectValueChangeReason::Typeahead
                            )]
                        );
                    }
                    Mode::Open
                    | Mode::ReadOnlyOpen
                    | Mode::MultipleOpen
                    | Mode::TriggerDisabledOpen => {
                        assert_eq!(view.selected, before);
                        assert!(view.value_requests.is_empty());
                        assert!(
                            view.observed_item_states
                                .borrow()
                                .get(&2)
                                .unwrap()
                                .highlighted
                        );
                    }
                    _ => {
                        assert_eq!(view.selected, before);
                        assert!(view.value_requests.is_empty());
                    }
                }
            });
        }
    }

    #[gpui::test]
    fn focused_nested_input_keeps_its_native_composition_and_rejects_old_select_callbacks(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| EditableOption {
            open: true,
            value: Selection::Single(None),
            input_focus: cx.focus_handle(),
            text: "A🙂Z".into(),
            selection: None,
            submissions: 0,
            inner_open_requests: 0,
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        let handle = cx.update(|window, _| window.window_handle());
        let mut test_window = cx.cx.test_window(handle);
        let mut old_select = test_window
            .take_input_handler()
            .expect("focused option adapter");
        assert!(old_select.query_accepts_focused_text_input());
        old_select.replace_and_mark_text_in_range(None, "富", Some(1..1));
        cx.update(|window, cx| {
            let focus = view.read(cx).input_focus.clone();
            focus.focus(window, cx);
        });
        draw(cx);
        assert!(!old_select.query_accepts_focused_text_input());
        old_select.replace_text_in_range(None, "富士");
        old_select.unmark_text();
        // Do not restore an obsolete adapter over the new focused input handler.
        drop(old_select);
        native(cx, |handler| {
            let handler = handler.expect("the focused child Input owns the current adapter");
            assert!(handler.query_accepts_focused_text_input());
            handler.replace_and_mark_text_in_range(Some(1..3), "é🙂", Some(1..3));
            assert_eq!(handler.marked_text_range(), Some(1..4));
            assert_eq!(handler.selected_text_range(false).unwrap().range, 2..4);
            let mut adjusted = None;
            assert_eq!(
                handler.text_for_range(0..5, &mut adjusted).as_deref(),
                Some("Aé🙂Z")
            );
        });
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| view.submissions),
            0,
            "the synthetic fallback Enter must not submit a composing Input"
        );
        native(cx, |handler| {
            let handler = handler.expect("child composition adapter");
            handler.replace_text_in_range(None, "富士");
            handler.unmark_text();
        });
        view.read_with(cx, |view, _| {
            assert_eq!(view.text.as_ref(), "A富士Z");
            assert_eq!(view.value, Selection::Single(None));
            assert!(view.open);
            assert_eq!(view.submissions, 0);
            assert_eq!(view.inner_open_requests, 0);
        });
        cx.update(|window, cx| assert!(view.read(cx).input_focus.is_focused(window)));
        native(cx, |handler| {
            let handler = handler.expect("focused child Input adapter");
            assert!(handler.marked_text_range().is_none());
            assert_eq!(handler.selected_text_range(false).unwrap().range, 3..3);
        });
    }
    // Insert inside the existing ime_native_adapter_regressions module.
    // Geometry fixture prerequisite: add .debug_selector(|| "select-host".into())
    // immediately after the existing Harness root div().id("host").

    #[gpui::test]
    fn disabling_native_text_eligibility_discards_preedit_before_same_focus_is_reenabled(
        cx: &mut TestAppContext,
    ) {
        for blocked in [
            Mode::ReadOnlyClosed,
            Mode::DisabledClosed,
            Mode::TriggerDisabledClosed,
        ] {
            let (view, cx) = cx.add_window_view(|_, _| {
                let mut view = Harness::new();
                view.ime_labels = Some(ime_labels());
                view.align_with_trigger = false;
                view
            });
            cx.update(|window, _| window.activate_window());
            draw(cx);
            focus_trigger(cx);
            let owner =
                cx.update(|window, cx| window.focused(cx).expect("focused enabled trigger"));
            native(cx, |handler| {
                let handler = handler.expect("enabled trigger adapter");
                assert!(handler.query_accepts_focused_text_input());
                handler.replace_and_mark_text_in_range(None, "古い変換", Some(4..4));
                assert_eq!(handler.marked_text_range(), Some(0..4));
            });
            view.update(cx, |view, cx| {
                match blocked {
                    Mode::ReadOnlyClosed => view.read_only = true,
                    Mode::DisabledClosed => view.disabled = true,
                    Mode::TriggerDisabledClosed => view.trigger_disabled = true,
                    _ => unreachable!(),
                }
                cx.notify();
            });
            draw(cx);
            let accepts = native(cx, |handler| match handler {
                Some(handler) => handler.query_accepts_focused_text_input(),
                None => false,
            });
            assert!(!accepts, "{blocked:?}");
            view.read_with(cx, |view, _| {
                assert!(view.value_requests.is_empty());
                assert!(view.open_requests.is_empty());
                assert_eq!(view.selected, Selection::Single(None));
                assert!(!view.open);
            });
            view.update(cx, |view, cx| {
                view.read_only = false;
                view.disabled = false;
                view.trigger_disabled = false;
                cx.notify();
            });
            draw(cx);
            cx.update(|window, _| assert!(owner.is_focused(window), "{blocked:?}"));
            native(cx, |handler| {
                let handler = handler.expect("same trigger adapter after eligibility returns");
                assert!(handler.query_accepts_focused_text_input());
                assert!(
                    handler.marked_text_range().is_none(),
                    "old marked text must not revive: {blocked:?}"
                );
                assert_eq!(handler.selected_text_range(false).unwrap().range, 0..0);
                let mut adjusted = None;
                assert_eq!(
                    handler.text_for_range(0..4, &mut adjusted).as_deref(),
                    Some("")
                );
                assert_eq!(adjusted, Some(0..0));
                handler.replace_text_in_range(None, "富士");
            });
            view.read_with(cx, |view, _| {
                assert_eq!(view.selected, Selection::Single(Some(2)), "{blocked:?}");
                assert_eq!(
                    view.value_requests,
                    vec![(
                        Selection::Single(Some(2)),
                        SelectValueChangeReason::Typeahead
                    )]
                );
                assert!(view.open_requests.is_empty());
                assert!(!view.open);
            });
        }
    }

    #[gpui::test]
    fn native_candidate_bounds_follow_the_visual_trigger_at_each_host_scale(
        cx: &mut TestAppContext,
    ) {
        for scale in [1., 1.25] {
            let (view, cx) = cx.add_window_view(|_, _| {
                let mut view = Harness::new();
                view.scale = scale;
                view.top_padding = px(160.);
                view.left_padding = px(80.);
                view.align_with_trigger = false;
                view
            });
            cx.update(|window, _| window.activate_window());
            draw(cx);
            focus_trigger(cx);
            let host = cx.debug_bounds("select-host").expect("raw host bounds");
            let trigger = cx
                .debug_bounds("select-trigger")
                .expect("raw trigger bounds");
            // Debug bounds are unscaled layout coordinates. The host is the sole
            // transformed ancestor in this fixture and scales about its center.
            let center = host.center();
            let expected = gpui::Bounds::new(
                gpui::point(
                    center.x + (trigger.origin.x - center.x) * scale,
                    center.y + (trigger.origin.y - center.y) * scale,
                ),
                gpui::size(trigger.size.width * scale, trigger.size.height * scale),
            );
            let candidate = native(cx, |handler| {
                let handler = handler.expect("focused trigger adapter");
                assert!(handler.query_accepts_focused_text_input());
                handler.replace_and_mark_text_in_range(None, "富", Some(1..1));
                handler
                    .bounds_for_range(0..1)
                    .expect("candidate window anchor")
            });
            assert_eq!(
                candidate, expected,
                "candidate bounds must apply scale once: {scale}"
            );
            view.read_with(cx, |view, _| {
                assert!(view.value_requests.is_empty());
                assert!(view.open_requests.is_empty());
                assert!(!view.open);
            });
        }
    }
}

struct DefaultPartsFixture {
    selected: Selection<&'static str>,
    open: bool,
    invalid: bool,
    explicit_invalid: bool,
    observed: Rc<Cell<Option<SelectTriggerState>>>,
}
impl Render for DefaultPartsFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let observed = self.observed.clone();
        let mut appearance = SelectAppearance::new(
            move |state| {
                observed.set(Some(state));
                crate::select::SelectTriggerAppearance {
                    base: StyleRefinement::default()
                        .w(px(160.))
                        .h(px(32.))
                        .flex()
                        .items_center(),
                    ..crate::select::SelectTriggerAppearance::default()
                }
            },
            |_| div().size(px(16.)).into_any_element(),
        );
        appearance.popup = StyleRefinement::default().w(px(160.));
        appearance.item = StyleRefinement::default().h(px(28.)).flex();
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let selected = cx.listener(|this, value: &Selection<&'static str>, _, cx| {
            this.selected = value.clone();
            cx.notify();
        });
        Field::new(
            "fruits",
            Select::new("default-parts", self.selected.clone(), self.open)
                .appearance(appearance)
                .invalid(self.explicit_invalid)
                .placeholder("Choose a fruit")
                .accessibility_label("Fruit")
                .item(SelectItem::new("apple", "apple", "Apple"))
                .item(SelectItem::new("banana", "banana", "Banana"))
                .on_open_change(move |value, _, window, cx| open(&value, window, cx))
                .on_value_change(move |value, _, window, cx| selected(value, window, cx)),
        )
        .invalid(self.invalid)
    }
}
#[gpui::test]
fn default_parts_use_owned_values_and_field_invalidity_without_caller_assembly(
    cx: &mut TestAppContext,
) {
    let observed = Rc::new(Cell::new(None));
    let captured = observed.clone();
    let (view, cx) = cx.add_window_view(|_, _| DefaultPartsFixture {
        selected: Selection::Single(None),
        open: false,
        invalid: true,
        explicit_invalid: false,
        observed: captured,
    });
    draw(cx);
    assert_eq!(
        observed.get(),
        Some(SelectTriggerState {
            placeholder: true,
            disabled: false,
            invalid: true,
            open: false,
        })
    );
    for (field_invalid, explicit_invalid) in [(false, true), (false, false), (true, true)] {
        view.update(cx, |view, cx| {
            view.invalid = field_invalid;
            view.explicit_invalid = explicit_invalid;
            cx.notify();
        });
        draw(cx);
        assert_eq!(
            observed.get().unwrap().invalid,
            field_invalid || explicit_invalid
        );
    }
    cx.update(|window, cx| window.focus_next(cx));
    key(cx, "enter");
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
    key(cx, "end");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some("banana"))
    );
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[test]
fn clear_option_is_distinct_from_an_option_typed_value() {
    let compare: ItemEquality<Option<&str>> = Rc::new(|left, right| left == right);
    assert!(selection_contains_item(
        &Selection::Single(None),
        &None,
        &compare
    ));
    assert!(!selection_contains_item(
        &Selection::Single(Some(None)),
        &None,
        &compare
    ));
    assert!(selection_contains_item(
        &Selection::Single(Some(None)),
        &Some(None),
        &compare
    ));
}
#[test]
#[should_panic(expected = "a clear item requires single selection")]
fn multiple_selection_rejects_a_clear_item() {
    let _ = Select::<u8>::new("multiple-clear", Selection::Multiple(Vec::new()), false)
        .clear_item("clear", "None");
}
#[test]
#[should_panic(expected = "duplicate item value")]
fn duplicate_clear_items_are_rejected() {
    let _ = Select::<u8>::new("duplicate-clear", Selection::Single(None), false)
        .clear_item("first-clear", "None")
        .clear_item("second-clear", "None");
}
#[gpui::test]
fn clear_item_uses_native_commit_and_retains_the_empty_field_contract(cx: &mut TestAppContext) {
    struct ClearFixture {
        selected: Selection<u8>,
        open: bool,
        reasons: Vec<SelectValueChangeReason>,
        invalid: bool,
    }
    impl Render for ClearFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let appearance = SelectAppearance::new(
                |_| crate::select::SelectTriggerAppearance {
                    base: StyleRefinement::default().w(px(160.)).h(px(32.)),
                    ..crate::select::SelectTriggerAppearance::default()
                },
                |_| div().size(px(16.)).into_any_element(),
            );
            let view = cx.entity().downgrade();
            let opened = cx.listener(|this, open: &bool, _, cx| {
                this.open = *open;
                cx.notify();
            });
            let change = cx.listener(|this, selected: &Selection<u8>, _, cx| {
                this.selected = selected.clone();
                cx.notify();
            });
            let field_state = cx.listener(|this, state: &crate::FieldState, _, _| {
                this.invalid = state.invalid();
            });
            let control = Select::new("clearable", self.selected.clone(), self.open)
                .appearance(appearance)
                .placeholder("Select a fruit")
                .clear_item("clear", "Select a fruit")
                .item(SelectItem::new("apple", 1, "Apple"))
                .on_open_change(move |open, _, window, cx| opened(&open, window, cx))
                .on_value_change(move |selected, reason, window, cx| {
                    change(selected, window, cx);
                    if let Some(view) = view.upgrade() {
                        view.update(cx, |this, _| this.reasons.push(reason));
                    }
                });
            Field::new("required-clear", control)
                .required("Choose a fruit")
                .validation_mode(FieldValidationMode::OnChange)
                .on_state_change(field_state)
        }
    }
    let (view, cx) = cx.add_window_view(|_, _| ClearFixture {
        selected: Selection::Single(Some(1)),
        open: false,
        reasons: Vec::new(),
        invalid: false,
    });
    draw(cx);
    cx.update(|window, cx| window.focus_next(cx));
    key(cx, "enter");
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
    key(cx, "home");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.reasons.clone()),
        vec![SelectValueChangeReason::Keyboard]
    );
    assert!(view.read_with(cx, |view, _| view.invalid));
    assert!(!Select::<u8>::new("empty-field", Selection::Single(None), false).field_filled());
}

#[derive(Clone, Copy)]
enum PaddingArrangement {
    Flat,
    ExplicitGroup,
    Segments,
    Bare,
}
struct PopupPaddingFixture {
    arrangement: PaddingArrangement,
}
impl Render for PopupPaddingFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let popup_color: gpui::Hsla = gpui::rgb(0xc13759).into();
        let item_color: gpui::Hsla = gpui::rgb(0x26b497).into();
        let item = |id: &'static str| {
            SelectItem::new(id, id, id)
                .h(px(24.))
                .w_full()
                .bg(item_color)
        };
        let mut select = Select::new(
            "padding-select",
            Selection::Single(None::<&'static str>),
            true,
        )
        .positioner(SelectPositioner::new().align_item_with_trigger(false))
        .trigger_style(StyleRefinement::default().w(px(160.)).h(px(24.)))
        .popup_style(StyleRefinement::default().w(px(160.)).bg(popup_color));
        if !matches!(self.arrangement, PaddingArrangement::Bare) {
            let mut p = SelectAppearance::new(
                |_| crate::select::SelectTriggerAppearance::default(),
                |_| div().into_any_element(),
            );
            p.group = StyleRefinement::default().p(px(4.));
            p.separator = StyleRefinement::default().h(px(1.)).w_full();
            select = select.appearance(p);
        }
        select = match self.arrangement {
            PaddingArrangement::ExplicitGroup => {
                select.group(SelectGroup::new("explicit").item(item("a")).item(item("b")))
            }
            PaddingArrangement::Segments => select
                .item(item("a"))
                .item(item("b"))
                .separator(SelectSeparator::new("separator"))
                .item(item("c")),
            _ => select.item(item("a")).item(item("b")),
        };
        div().p(px(20.)).child(select)
    }
}
fn painted_padding_bounds(cx: &mut VisualTestContext) -> (Bounds<Pixels>, Vec<Bounds<Pixels>>) {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let convert = |bounds: Bounds<gpui::ScaledPixels>| {
            Bounds::new(
                bounds.origin.map(|v| px(v.0 / scale)),
                gpui::size(
                    px(bounds.size.width.0 / scale),
                    px(bounds.size.height.0 / scale),
                ),
            )
        };
        let popup_color: gpui::Hsla = gpui::rgb(0xc13759).into();
        let item_color: gpui::Hsla = gpui::rgb(0x26b497).into();
        let quads = window.painted_quads();
        let popup = convert(
            quads
                .iter()
                .find(|quad| quad.background.as_solid() == Some(popup_color))
                .expect("painted popup")
                .bounds,
        );
        let mut items = quads
            .iter()
            .filter(|quad| quad.background.as_solid() == Some(item_color))
            .map(|quad| convert(quad.bounds))
            .collect::<Vec<_>>();
        items.sort_by(|a, b| f32::from(a.top()).total_cmp(&f32::from(b.top())));
        (popup, items)
    })
}
#[gpui::test]
fn styled_flat_select_items_keep_the_same_painted_group_padding_as_explicit_groups(
    cx: &mut TestAppContext,
) {
    for arrangement in [
        PaddingArrangement::Flat,
        PaddingArrangement::ExplicitGroup,
        PaddingArrangement::Segments,
        PaddingArrangement::Bare,
    ] {
        let (_, cx) = cx.add_window_view(|_, _| PopupPaddingFixture { arrangement });
        draw(cx);
        let (popup, items) = painted_padding_bounds(cx);
        let padding = if matches!(arrangement, PaddingArrangement::Bare) {
            px(0.)
        } else {
            px(4.)
        };
        assert_eq!(
            items.len(),
            if matches!(arrangement, PaddingArrangement::Segments) {
                3
            } else {
                2
            }
        );
        assert_eq!(
            items[0].top() - popup.top(),
            padding,
            "first painted item inset"
        );
        assert_eq!(
            popup.bottom() - items.last().unwrap().bottom(),
            padding,
            "last painted item inset"
        );
        for item in &items {
            assert_eq!(
                item.left() - popup.left(),
                padding,
                "painted item left inset"
            );
            assert_eq!(
                popup.right() - item.right(),
                padding,
                "painted item right inset"
            );
        }
        assert_eq!(
            items[1].top(),
            items[0].bottom(),
            "consecutive flat rows share one padded group"
        );
        if matches!(arrangement, PaddingArrangement::Segments) {
            assert_eq!(
                items[2].top() - items[1].bottom(),
                px(9.),
                "separator splits two independently padded flat segments"
            );
        }
    }
}

#[gpui::test]
fn list_layers_receive_current_native_rows_and_separate_input_origins(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.selected = Selection::Single(Some(0));
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    let first = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert!(first.open);
    assert!(first.open_session > 0);
    assert_eq!(first.rows.len(), 4);
    assert!(first.rows.iter().all(|row| row.bounds.is_some()));
    assert!(first.list_bounds.is_some());
    assert_eq!(first.selected_ids.len(), 1);
    assert_eq!(first.keyboard_focused, Some(first.rows[0].id.clone()));
    assert!(first.keyboard_origin);
    assert!(first.pointer_highlighted.is_none());
    let target = cx.debug_bounds("option-2").unwrap().center();
    cx.simulate_mouse_move(target, None, Modifiers::default());
    draw(cx);
    let pointer = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert_eq!(
        pointer.pointer_highlighted,
        Some(pointer.rows[2].id.clone())
    );
    assert!(!pointer.keyboard_origin);
    assert!(pointer.keyboard_focused.is_none());
    let disabled = cx.debug_bounds("option-1").unwrap().center();
    cx.simulate_mouse_move(disabled, None, Modifiers::default());
    draw(cx);
    let disabled_hover = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert_eq!(disabled_hover.pointer_position, Some(disabled));
    assert!(!disabled_hover.rows[1].enabled);
    cx.simulate_mouse_move(gpui::point(px(900.), px(900.)), None, Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| {
        view.presentation_samples
            .borrow()
            .last()
            .unwrap()
            .pointer_position
            .is_none()
    }));
    key(cx, "escape");
    key(cx, "down");
    let reopened = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert!(reopened.open_session > first.open_session);
    assert!(reopened.pointer_highlighted.is_none());
    assert!(view.read_with(cx, |view, _| view.viewport_wraps.get()) > 0);
}

#[gpui::test]
fn pointer_acknowledgement_restarts_and_cancels_on_escape_and_reopen(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.acknowledgement_delay = Duration::from_millis(300);
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    let first = cx.debug_bounds("option-0").unwrap().center();
    cx.simulate_click(first, Modifiers::default());
    draw(cx);
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(0))
    );
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    let second = cx.debug_bounds("option-2").unwrap().center();
    cx.simulate_click(second, Modifiers::default());
    draw(cx);
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(150));
    cx.run_until_parked();
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "escape");
    key(cx, "down");
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    draw(cx);
    assert!(
        view.read_with(cx, |view, _| view.open),
        "previous open session must not close a reopened popup"
    );
    let second = cx.debug_bounds("option-2").unwrap().center();
    cx.simulate_click(second, Modifiers::default());
    draw(cx);
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn native_default_icon_slots_expose_facts_without_stealing_input_or_names(cx: &mut TestAppContext) {
    struct IconFixture {
        open: bool,
        seen: Rc<RefCell<Vec<(SelectGlyph, SelectIconPresentation)>>>,
        leading: Rc<RefCell<Vec<SelectIconPresentation>>>,
        icon_clicks: Rc<Cell<usize>>,
    }
    impl Render for IconFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = SelectAppearance::new(
                |_| super::super::SelectTriggerAppearance {
                    base: StyleRefinement::default()
                        .w(px(180.))
                        .h(px(36.))
                        .flex()
                        .items_center(),
                    ..Default::default()
                },
                |_| gpui::Empty.into_any_element(),
            );
            appearance.popup = StyleRefinement::default().w(px(180.));
            appearance.item = StyleRefinement::default().h(px(32.)).flex();
            let seen = self.seen.clone();
            let parts = SelectPartsPresentation::new()
                .item_selected(StyleRefinement::default().bg(gpui::rgb(0x235689)))
                .item_transition(gpui::StyleTransition::text_border_colors(
                    gpui::Animation::new(Duration::from_millis(80)),
                ))
                .indicator_keep_mounted(true)
                .glyph_with_state(move |part, facts, _, _| {
                    seen.borrow_mut().push((part, facts.clone()));
                    div().size(px(12.)).into_any_element()
                });
            let leading = self.leading.clone();
            let clicks = self.icon_clicks.clone();
            let item_seen = self.leading.clone();
            let open = cx.listener(|this, open: &bool, _, cx| {
                this.open = *open;
                cx.notify();
            });
            Select::new("icons", Selection::Single(Some(1u8)), self.open)
                .appearance(appearance)
                .parts_presentation(parts)
                .accessibility_label("Icon select")
                .leading_icon(move |facts, _, _| {
                    leading.borrow_mut().push(facts.clone());
                    let clicks = clicks.clone();
                    div()
                        .id("decorative-trigger-icon")
                        .debug_selector(|| "decorative-trigger-icon".into())
                        .size(px(12.))
                        .role(Role::Button)
                        .aria_label("Hidden icon action")
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                        .into_any_element()
                })
                .item(SelectItem::new("one", 1u8, "One").icon(move |facts, _, _| {
                    item_seen.borrow_mut().push(facts.clone());
                    div().size(px(12.)).into_any_element()
                }))
                .item(SelectItem::new("two", 2u8, "Two"))
                .on_open_change(move |value, _, window, cx| open(&value, window, cx))
        }
    }
    let seen = Rc::new(RefCell::new(Vec::new()));
    let leading = Rc::new(RefCell::new(Vec::new()));
    let clicks = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, _| IconFixture {
        open: false,
        seen: seen.clone(),
        leading: leading.clone(),
        icon_clicks: clicks.clone(),
    });
    draw(cx);
    activate_accessibility(cx);
    assert!(
        leading
            .borrow()
            .iter()
            .any(|facts| facts.id == "icons".into() && facts.selected && !facts.open)
    );
    let icon = cx.debug_bounds("decorative-trigger-icon").unwrap();
    cx.simulate_click(icon.center(), Modifiers::default());
    draw(cx);
    assert_eq!(
        clicks.get(),
        0,
        "decorative icon must not take the trigger's click"
    );
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(
        seen.borrow()
            .iter()
            .any(|(part, facts)| *part == SelectGlyph::Indicator && facts.selected && facts.open)
    );
    assert!(
        seen.borrow()
            .iter()
            .any(|(part, facts)| *part == SelectGlyph::Indicator && !facts.selected && facts.open),
        "keep_mounted must retain the unselected glyph for retraction"
    );
    assert!(
        leading
            .borrow()
            .iter()
            .any(|facts| facts.id == "one".into() && facts.selected)
    );
    let tree = accessibility_tree(cx);
    assert!(
        !tree
            .nodes
            .values()
            .any(|node| node.aria.label.as_deref() == Some("Hidden icon action"))
    );
    cx.update(|window, _| {
        assert!(
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background.as_solid() == Some(gpui::rgb(0x235689).into()))
        )
    });
}

fn nearest_decoration(facts: &SelectListPresentation) -> Option<ElementId> {
    let pointer = facts.pointer_position?;
    facts
        .rows
        .iter()
        .filter(|row| row.enabled)
        .min_by(|a, b| {
            let a = a.bounds.expect("measured row").center();
            let b = b.bounds.expect("measured row").center();
            f32::from(a.y - pointer.y)
                .abs()
                .total_cmp(&f32::from(b.y - pointer.y).abs())
        })
        .map(|row| row.id.clone())
}

#[gpui::test]
fn decorative_projection_shares_one_id_without_moving_native_focus_or_selection(
    cx: &mut TestAppContext,
) {
    let color: gpui::Hsla = gpui::rgb(0x147b36).into();
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.decorative_parts = Some(
            SelectPartsPresentation::new()
                .decorative_active_row(nearest_decoration)
                .item_decorative_active(StyleRefinement::default().text_color(color)),
        );
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    let before = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert!(before.decorative_active_id.is_none());
    let focus = cx.update(|window, cx| window.focused(cx));
    let disabled = cx.debug_bounds("option-1").unwrap();
    let pointer = gpui::point(disabled.center().x, disabled.bottom() - px(1.));
    cx.simulate_mouse_move(pointer, None, Modifiers::default());
    draw(cx);
    let facts = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    let expected = facts.rows[2].id.clone();
    assert_eq!(facts.decorative_active_id, Some(expected.clone()));
    assert_eq!(
        cx.update(|window, cx| window.focused(cx)),
        focus,
        "decorative nearest must not become keyboard navigation"
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(None)
    );
    let rows = view.read_with(cx, |view, _| view.decorative_rows.borrow().clone());
    assert!(rows[&2].0.decorative_active);
    assert_eq!(rows[&2].1, color);
    assert!(
        rows.iter()
            .all(|(index, (icon, _))| icon.decorative_active == (*index == 2)),
        "all row icons must use the layer's latched ID"
    );
    key(cx, "down");
    let facts = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert!(facts.decorative_active_id.is_none());
    assert!(facts.pointer_position.is_none());
    assert!(facts.keyboard_focused.is_some());
    key(cx, "escape");
    key(cx, "down");
    assert!(view.read_with(cx, |view, _| {
        view.presentation_samples
            .borrow()
            .last()
            .unwrap()
            .decorative_active_id
            .is_none()
    }));
}

#[gpui::test]
fn keyboard_decoration_uses_the_registered_focus_row_without_a_pointer(
    cx: &mut TestAppContext,
) {
    let color: gpui::Hsla = gpui::rgb(0x147b36).into();
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.decorative_parts = Some(
            SelectPartsPresentation::new()
                .decorative_active_row(|facts| {
                    if facts.keyboard_origin {
                        facts.keyboard_focused.clone()
                    } else {
                        nearest_decoration(facts)
                    }
                })
                .item_decorative_active(StyleRefinement::default().text_color(color)),
        );
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    draw(cx);
    for navigation in ["down", "home", "end"] {
        key(cx, navigation);
        draw(cx);
        let facts = view.read_with(cx, |view, _| {
            view.presentation_samples.borrow().last().unwrap().clone()
        });
        assert!(facts.keyboard_origin);
        assert!(facts.pointer_position.is_none());
        let expected = facts.keyboard_focused.expect("keyboard focus row");
        assert_eq!(facts.decorative_active_id, Some(expected.clone()));
        let rows = view.read_with(cx, |view, _| view.decorative_rows.borrow().clone());
        assert_eq!(
            rows.values().filter(|(icon, _)| icon.decorative_active).count(),
            1,
        );
        let (icon, foreground) = rows.values().find(|(icon, _)| icon.decorative_active).unwrap();
        assert_eq!(icon.id, expected);
        assert_eq!(*foreground, color);
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            Selection::Single(None),
        );
    }
    let last_open = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    let sample_count = view.read_with(cx, |view, _| view.presentation_samples.borrow().len());
    key(cx, "escape");
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.presentation_samples.borrow().len()),
        sample_count,
        "closed content does not publish a new presentation snapshot",
    );
    key(cx, "down");
    draw(cx);
    let reopened = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert!(reopened.open_session > last_open.open_session);
    assert_eq!(reopened.decorative_active_id, reopened.keyboard_focused);
    assert_eq!(reopened.decorative_active_id, Some(reopened.rows[0].id.clone()));
    assert_ne!(reopened.decorative_active_id, last_open.decorative_active_id);
}

#[gpui::test]
fn decorative_projection_remeasures_after_scroll_and_ancestor_scale(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.option_count = 40;
        view.list_max_height = Some(px(120.));
        view.decorative_parts =
            Some(SelectPartsPresentation::new().decorative_active_row(nearest_decoration));
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    let bounds = view.read_with(cx, |view, _| {
        view.presentation_samples
            .borrow()
            .last()
            .unwrap()
            .viewport_bounds
    });
    let pointer = bounds.center();
    cx.simulate_mouse_move(pointer, None, Modifiers::default());
    draw(cx);
    let initial = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert_eq!(initial.decorative_active_id, nearest_decoration(&initial));
    wheel(cx, pointer);
    draw(cx);
    let wheeled = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert_eq!(wheeled.decorative_active_id, nearest_decoration(&wheeled));
    assert_ne!(
        wheeled.decorative_active_id, initial.decorative_active_id,
        "wheel movement must not project using pre-scroll bounds"
    );
    view.update(cx, |view, cx| {
        view.scale = 0.8;
        cx.notify();
    });
    draw(cx);
    draw(cx);
    let scaled = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    if scaled.viewport_bounds.contains(&pointer) {
        assert_eq!(scaled.decorative_active_id, nearest_decoration(&scaled));
    } else {
        assert!(scaled.decorative_active_id.is_none());
    }
    key(cx, "end");
    let scrolled = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert!(
        scrolled.decorative_active_id.is_none(),
        "keyboard scrolling must not reuse an old hover ID"
    );
    let pointer = scrolled.viewport_bounds.center();
    cx.simulate_mouse_move(pointer, None, Modifiers::default());
    draw(cx);
    draw(cx);
    let scrolled = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert_eq!(scrolled.decorative_active_id, nearest_decoration(&scrolled));
}

#[gpui::test]
fn explicit_keyboard_and_accessibility_item_presses_acknowledge_before_closing(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.acknowledgement_delay = Duration::from_millis(300);
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    key(cx, "enter");
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(0))
    );
    cx.executor().advance_clock(Duration::from_millis(299));
    cx.run_until_parked();
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    activate_accessibility(cx);
    let tree = accessibility_tree(cx);
    let trigger = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "ComboBox")
        .unwrap();
    accessible_click(cx, trigger);
    let tree = accessibility_tree(cx);
    let option = tree
        .nodes
        .values()
        .find(|node| {
            node.aria.role == "ListBoxOption" && node.aria.label.as_deref() == Some("Fuji")
        })
        .unwrap();
    accessible_click(cx, option);
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.open));
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn closed_typeahead_does_not_start_an_item_press_acknowledgement(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.acknowledgement_delay = Duration::from_millis(300);
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "f");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        Selection::Single(Some(2))
    );
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open_requests.is_empty()));
}

#[gpui::test]
fn viewport_presentation_preserves_native_layout_scroll_and_keyboard_reveal(
    cx: &mut TestAppContext,
) {
    let mask_bounds = Rc::new(Cell::new(None));
    let bar_state = Rc::new(Cell::new(None));
    let mask_calls = Rc::new(Cell::new(0usize));
    let mask_capture = mask_bounds.clone();
    let state_capture = bar_state.clone();
    let calls_capture = mask_calls.clone();
    let (view, cx) = cx.add_window_view(|_, _| {
        let mut view = Harness::new();
        view.option_count = 40;
        view.list_max_height = Some(px(120.));
        view.viewport_decorator = Some(Rc::new(move |native| {
            let state = state_capture.clone();
            let mask = mask_capture.clone();
            let calls = calls_capture.clone();
            native
                .scrollbar(
                    crate::ScrollAreaScrollbar::new(
                        gpui::Axis::Vertical,
                        crate::ScrollAreaThumb::new().bg(gpui::rgb(0x5a174b)),
                    )
                    .w(px(10.))
                    .state_style(move |facts| {
                        state.set(Some(*facts));
                        StyleRefinement::default()
                    }),
                )
                .mask(move |bounds, _, window| {
                    mask.set(Some(bounds));
                    calls.set(calls.get() + 1);
                    window.paint_quad(gpui::fill(bounds, gpui::white()));
                })
        }));
        view
    });
    draw(cx);
    focus_trigger(cx);
    key(cx, "down");
    let before = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert!(
        mask_calls.get() > 0,
        "the public presentation hook must actually paint its mask"
    );
    assert_eq!(
        mask_bounds.get(),
        Some(before.viewport_bounds),
        "decoration must preserve the native viewport's layout box"
    );
    assert!(bar_state.get().unwrap().area.max_position.y > px(0.));
    assert_eq!(bar_state.get().unwrap().area.position.y, px(0.));
    let origin = before.rows[0].bounds.unwrap().top();
    wheel(cx, before.viewport_bounds.center());
    draw(cx);
    let after = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    assert_eq!(before.viewport_bounds, after.viewport_bounds);
    assert_eq!(
        origin - after.rows[0].bounds.unwrap().top(),
        px(48.),
        "one native wheel event must scroll once"
    );
    assert_eq!(
        bar_state.get().unwrap().area.position.y,
        px(48.),
        "scrollbar must observe the same native handle as the rows"
    );
    key(cx, "end");
    let revealed = view.read_with(cx, |view, _| {
        view.presentation_samples.borrow().last().unwrap().clone()
    });
    let last = revealed.rows.last().unwrap().bounds.unwrap();
    assert!(
        last.bottom() <= revealed.viewport_bounds.bottom() + px(1.),
        "native keyboard reveal must survive presentation: {last:?}, {:?}",
        revealed.viewport_bounds
    );
    assert!(
        view.read_with(cx, |view, _| view.viewport_wraps.get()) > 0,
        "the existing viewport_slot remains connected"
    );
}


mod select_scale_measurement {
    use super::*;

    struct Fixture {
        count: usize,
        open: bool,
        generated: Rc<Cell<usize>>,
    }

    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = SelectAppearance::new(
                |_| crate::SelectTriggerAppearance {
                    base: StyleRefinement::default().w(px(240.)).h(px(32.)).flex().items_center(),
                    ..Default::default()
                },
                |_| gpui::Empty.into_any_element(),
            );
            appearance.popup = StyleRefinement::default().w(px(240.)).max_h(px(160.));
            appearance.item = StyleRefinement::default().h(px(24.)).flex().items_center();
            appearance.scroll_arrow = StyleRefinement::default().h(px(0.)).overflow_hidden();
            let mut select = Select::new("scale-select", Selection::Single(None::<usize>), self.open)
                .appearance(appearance)
                .positioner(SelectPositioner::new().align_item_with_trigger(false))
                .accessibility_label("Scale select");
            for index in 0..self.count {
                let generated = self.generated.clone();
                select.entries.push(SelectEntry::Item(
                    SelectItem::new(("scale-option", index), index, format!("Option {index:05}"))
                        .icon(move |_, _, _| {
                            generated.set(generated.get() + 1);
                            div().size(px(12.)).into_any_element()
                        }),
                ));
            }
            // Match the public builder's validation once, excluding repeated builder validation
            // so the measurement isolates option rendering rather than insertion complexity.
            select.validate_entries();
            select
        }
    }

    #[gpui::test]
    fn repeatable_options_forced_draw_measurement(cx: &mut TestAppContext) {
        for count in [100, 1_000, 10_000] {
            let generated = Rc::new(Cell::new(0));
            let (view, cx) = cx.add_window_view(|_, _| Fixture {
                count,
                open: false,
                generated: generated.clone(),
            });
            draw(cx);
            assert_eq!(generated.get(), 0, "closed options must not be laid out");
            view.update(cx, |view, cx| {
                view.open = true;
                cx.notify();
            });
            generated.set(0);
            let started = std::time::Instant::now();
            draw(cx);
            eprintln!(
                "SELECT_SCALE count={count} phase=open icon_factory_calls={} two_draw_wall_ms={:.3}",
                generated.get(), started.elapsed().as_secs_f64() * 1000.,
            );
            assert!(generated.get() > 0, "open options must render");
            generated.set(0);
            view.update(cx, |_, cx| cx.notify());
            let started = std::time::Instant::now();
            draw(cx);
            eprintln!(
                "SELECT_SCALE count={count} phase=forced_redraw icon_factory_calls={} two_draw_wall_ms={:.3}",
                generated.get(), started.elapsed().as_secs_f64() * 1000.,
            );
            assert!(generated.get() > 0, "forced redraw must render options");
        }
    }
}

#[test]
fn incremental_validation_compares_each_new_value_only_with_prior_values() {
    #[derive(Clone)]
    struct Counted {
        value: usize,
        comparisons: Rc<Cell<usize>>,
    }
    impl PartialEq for Counted {
        fn eq(&self, other: &Self) -> bool {
            self.comparisons.set(self.comparisons.get() + 1);
            self.value == other.value
        }
    }
    let comparisons = Rc::new(Cell::new(0));
    let mut select = Select::new("validation-scale", Selection::Single(None), false);
    let count = 128;
    for index in 0..count {
        select = select.item(SelectItem::new(("value", index), Counted {
            value: index,
            comparisons: comparisons.clone(),
        }, format!("Value {index}")));
    }
    assert_eq!(comparisons.get(), count * (count - 1) / 2,
        "Appending a unique option must not recompare pairs from validated prefixes");
}

#[test]
#[should_panic(expected = "duplicate item value")]
fn incremental_validation_rejects_duplicates_inside_new_group_immediately() {
    let _ = Select::new("duplicate-group", Selection::Single(None::<usize>), false)
        .group(SelectGroup::new("group")
            .item(SelectItem::new("first", 1, "First"))
            .item(SelectItem::new("second", 1, "Second")));
}

#[test]
#[should_panic(expected = "duplicate item id")]
fn incremental_validation_rejects_group_item_colliding_with_prior_group_id() {
    let _ = Select::new("duplicate-id", Selection::Single(None::<usize>), false)
        .group(SelectGroup::new("prior-group").item(SelectItem::new("first", 1, "First")))
        .group(SelectGroup::new("next-group").item(SelectItem::new("prior-group", 2, "Second")));
}

#[derive(gpui::IntoElement)]
struct CapturedSelectRuntime<T: Clone + PartialEq + 'static> {
    child: Select<T>,
    id: ElementId,
    captured: Rc<RefCell<Option<Entity<Runtime>>>>,
}
impl<T: Clone + PartialEq + 'static> RenderOnce for CapturedSelectRuntime<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rendered = self.child.render(window, cx).into_any_element();
        let state = window.use_keyed_state((self.id, "select-runtime"), cx,
            |_, _| -> Runtime { panic!("Select runtime must already exist") });
        *self.captured.borrow_mut() = Some(state);
        rendered
    }
}
fn capture_select_runtime<T: Clone + PartialEq + 'static>(
    child: Select<T>,
    id: &'static str,
    captured: Rc<RefCell<Option<Entity<Runtime>>>>,
) -> CapturedSelectRuntime<T> {
    CapturedSelectRuntime { child, id: id.into(), captured }
}

#[gpui::test]
fn repeatable_flat_select_bounds_generation_and_preserves_variable_heights(cx: &mut TestAppContext) {
    struct Fixture {
        heights: Vec<Pixels>,
        generated: Rc<Cell<usize>>,
        runtime: Rc<RefCell<Option<Entity<Runtime>>>>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = SelectAppearance::new(
                |_| crate::SelectTriggerAppearance {
                    base: StyleRefinement::default().w(px(240.)).h(px(32.)),
                    ..Default::default()
                },
                |_| gpui::Empty.into_any_element(),
            );
            appearance.popup = StyleRefinement::default().w(px(240.)).max_h(px(55.));
            appearance.scroll_arrow = StyleRefinement::default().h(px(0.)).overflow_hidden();
            let mut select = Select::new("variable-scale", Selection::Single(None::<usize>), true)
                .appearance(appearance)
                .positioner(SelectPositioner::new().align_item_with_trigger(false));
            for (index, height) in self.heights.iter().enumerate() {
                let generated = self.generated.clone();
                select = select.item(SelectItem::new(("row", index), index, format!("Row {index}"))
                    .h(*height)
                    .icon(move |_, _, _| {
                        generated.set(generated.get() + 1);
                        div().size(px(12.)).into_any_element()
                    }));
            }
            capture_select_runtime(select, "variable-scale", self.runtime.clone())
        }
    }
    let generated = Rc::new(Cell::new(0));
    let captured = Rc::new(RefCell::new(None));
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        heights: vec![px(20.), px(44.), px(28.)],
        generated: generated.clone(),
        runtime: captured.clone(),
    });
    draw(cx);
    {
        let state = captured.borrow().clone().expect("runtime captured during prepaint");
        state.read_with(cx, |runtime, _| {
        let list = runtime.virtual_list.as_ref().expect("repeatable flat rows use the native list");
        let total = list.max_offset_for_scrollbar().y + list.viewport_bounds().size.height;
        assert_eq!(total, px(92.), "Actual 20/44/28 heights must replace the initial hint");
        });
    }
    view.update(cx, |view, cx| {
        view.heights = vec![px(24.); 1_000];
        cx.notify();
    });
    generated.set(0);
    draw(cx);
    assert!(generated.get() > 0 && generated.get() < 200,
        "Only the viewport, overdraw and focused item may generate: {}", generated.get());
}

#[gpui::test]
fn owned_option_content_keeps_the_native_scroll_path(cx: &mut TestAppContext) {
    struct Fixture {
        runtime: Rc<RefCell<Option<Entity<Runtime>>>>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = SelectAppearance::new(
                |_| crate::SelectTriggerAppearance {
                    base: StyleRefinement::default().w(px(180.)).h(px(32.)),
                    ..Default::default()
                },
                |_| gpui::Empty.into_any_element(),
            );
            appearance.popup = StyleRefinement::default().w(px(180.)).max_h(px(120.));
            appearance.scroll_arrow = StyleRefinement::default().h(px(0.)).overflow_hidden();
            let select = Select::new("owned-select", Selection::Single(None::<usize>), true)
                .appearance(appearance)
                .positioner(SelectPositioner::new().align_item_with_trigger(false))
                .item(SelectItem::new("owned", 1, "Owned label")
                    .child(div().h(px(24.)).child("Owned content")))
                .item(SelectItem::new("once", 2, "Stateful label")
                    .child_with_state(|state| div().h(px(24.)).child(if state.selected { "Selected" } else { "Unselected" })));
            capture_select_runtime(select, "owned-select", self.runtime.clone())
        }
    }
    let captured = Rc::new(RefCell::new(None));
    let (_, cx) = cx.add_window_view(|_, _| Fixture { runtime: captured.clone() });
    draw(cx);
    {
        let state = captured.borrow().clone().expect("runtime captured during prepaint");
        state.read_with(cx, |runtime, _| {
        assert!(runtime.virtual_list.is_none(), "Owned content is never cloned or factory-reused");
        assert!(runtime.row_bounds[&ElementId::from("owned")].window_bounds.get().is_some());
        assert!(runtime.row_bounds[&ElementId::from("once")].window_bounds.get().is_some());
        });
    }
}


#[test]
fn virtual_arrow_eligibility_requires_an_exact_zero_height_contract() {
    assert!(zero_height_style(&StyleRefinement::default().h(px(0.))));
    assert!(zero_height_style(&StyleRefinement::default().h(px(0.)).min_h(px(0.))));
    assert!(!zero_height_style(&StyleRefinement::default().h(px(0.)).min_h(px(10.))));
    assert!(!zero_height_style(&StyleRefinement::default().h(px(0.)).py(px(2.))));
    assert!(!zero_height_style(&StyleRefinement::default().h(px(0.)).border_t_1()));
}

#[test]
fn repeated_item_focus_visible_matches_gpui_replacement_semantics() {
    let item = SelectItem::new("focus", 1usize, "Focus")
        .focus_visible(|style| style.h(px(10.)))
        .focus_visible(|style| style.w(px(20.)));
    let style = item.focus_style.expect("last focus style");
    assert_eq!(style.size.width, Some(gpui::Length::from(px(20.))));
    assert_eq!(style.size.height, None, "GPUI evaluates each callback from an empty refinement");
}

#[gpui::test]
fn prepared_flat_select_aligns_offscreen_selection_and_reveals_a_distinct_keyboard_target(cx: &mut TestAppContext) {
    struct Fixture {
        open: bool,
        runtime: Rc<RefCell<Option<Entity<Runtime>>>>,
        generated: Rc<Cell<usize>>,
        generated_indices: Rc<RefCell<HashSet<usize>>>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = SelectAppearance::new(
                |_| crate::SelectTriggerAppearance {
                    base: StyleRefinement::default().w(px(240.)).h(px(32.)).flex().items_center(),
                    ..Default::default()
                },
                |_| gpui::Empty.into_any_element(),
            );
            appearance.popup = StyleRefinement::default().w(px(240.)).max_h(px(160.));
            appearance.item = StyleRefinement::default().h(px(24.)).flex().items_center();
            appearance.item_text = StyleRefinement::default().line_height(px(20.));
            appearance.value = StyleRefinement::default().line_height(px(20.));
            appearance.group = StyleRefinement::default().flex().flex_col().flex_none().p(px(4.));
            appearance.scroll_arrow = StyleRefinement::default().h(px(12.));
            let mut select = Select::new("prepared-flat", Selection::Single(Some(720usize)), self.open)
                .appearance(appearance);
            for index in 0..1_000 {
                let generated = self.generated.clone();
                let generated_indices = self.generated_indices.clone();
                select = select.item(SelectItem::new(("prepared-row", index), index, format!("Option {index:03}"))
                    .icon(move |_, _, _| {
                        generated.set(generated.get() + 1);
                        generated_indices.borrow_mut().insert(index);
                        div().size(px(12.)).into_any_element()
                    }));
            }
            capture_select_runtime(select, "prepared-flat", self.runtime.clone())
        }
    }
    let captured = Rc::new(RefCell::new(None));
    let generated = Rc::new(Cell::new(0));
    let generated_indices = Rc::new(RefCell::new(HashSet::new()));
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        open: false,
        runtime: captured.clone(),
        generated: generated.clone(),
        generated_indices: generated_indices.clone(),
    });
    draw(cx);
    generated.set(0);
    generated_indices.borrow_mut().clear();
    view.update(cx, |view, cx| { view.open = true; cx.notify(); });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let state = captured.borrow().clone().expect("runtime captured during prepaint");
    {
        state.read_with(cx, |runtime, _| {
        assert!(runtime.virtual_list.is_some(), "Default item-aligned rows remain virtual with visible arrows");
        let list = runtime.virtual_list.as_ref().unwrap();
        assert!(list.viewport_bounds().size.height <= px(160.),
            "Flow group flex-none must not expand the native viewport beyond the popup cap: {:?}", list.viewport_bounds());
        assert!(list.max_offset_for_scrollbar().y > px(0.),
            "A thousand rows in a 160px popup must retain a positive scroll range");
        let reference = runtime.value_bounds.window_bounds.get().expect("trigger text measured");
        let selected = runtime.text_bounds[&ElementId::from(("prepared-row", 720usize))]
            .window_bounds.get().expect("offscreen selected text mounted on the first open frame");
        assert!(f32::from(reference.center().y - selected.center().y).abs() <= 0.5,
            "First-frame selected text must align to the trigger: reference={reference:?}, selected={selected:?}");
        let distinct = generated_indices.borrow().len();
        assert!(distinct > 0 && distinct < 200,
            "Offscreen alignment must generate a bounded subset, not all options: distinct={distinct}, factory_calls={}", generated.get());
        eprintln!("SELECT_PREPARED count=1000 distinct_rows={distinct} factory_calls={}", generated.get());
        });
    }
    key(cx, "down");
    {
        state.read_with(cx, |runtime, _| {
        let active = ElementId::from(("prepared-row", 721usize));
        let selected = ElementId::from(("prepared-row", 720usize));
        assert_eq!(runtime.highlighted.as_ref(), Some(&active));
        assert_eq!(runtime.selected_ids.as_ref(), &[selected]);
        assert!(runtime.row_bounds[&active].window_bounds.get().is_some(),
            "Keyboard reveal target must mount independently of alignment's selected text target");
        });
    }
}
