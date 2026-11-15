use crate::{Button, Select, SelectAppearance, SelectItem, Selection};
use chrono::{Datelike, Duration, Months};
use gpui::prelude::FluentBuilder as _;
pub use chrono::{NaiveDate as CalendarDate, Weekday as CalendarWeekday};
use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, Refineable, RenderOnce, Role, StatefulInteractiveElement,
    SharedString, StyleRefinement, Styled, Window, div, px,
};
use std::{cell::{Cell, RefCell}, collections::BTreeMap, num::NonZeroUsize, rc::Rc, time::{Duration as MotionDuration, Instant}};

/// A range with an explicit first date and an optional last date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarRange {
    start: CalendarDate,
    end: Option<CalendarDate>,
}
impl CalendarRange {
    pub fn new(start: CalendarDate, end: Option<CalendarDate>) -> Self {
        assert!(
            end.is_none_or(|end| end >= start),
            "CalendarRange: end {end:?} precedes start {start}"
        );
        Self { start, end }
    }
    pub fn start(self) -> CalendarDate {
        self.start
    }
    pub fn end(self) -> Option<CalendarDate> {
        self.end
    }
}
/// The caller owns the selected date or date range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarValue {
    Single(Option<CalendarDate>),
    Range(Option<CalendarRange>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarChangeReason {
    Pointer,
    Keyboard,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarCaptionLayout {
    Label,
    Dropdown { start_year: i32, end_year: i32 },
}

/// Placement of the native navigation controls relative to the caption.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalendarHeaderLayout {
    #[default]
    Split,
    Trailing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarNavigation {
    Previous,
    Next,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDayState {
    pub selected: bool,
    pub range_start: bool,
    pub range_end: bool,
    pub range_middle: bool,
    pub today: bool,
    pub outside: bool,
    pub disabled: bool,
}
/// Visible detail content with an explicit description owned by the day control.
pub struct CalendarDayDetail {
    description: SharedString,
    content: AnyElement,
}
impl CalendarDayDetail {
    pub fn description(&self) -> &SharedString { &self.description }
    pub fn into_content(self) -> AnyElement { self.content }
    pub fn new(description: impl Into<SharedString>, content: impl IntoElement) -> Self {
        Self { description: description.into(), content: content.into_any_element() }
    }
}
/// Prepared display content; the primitive keeps accessible relationships and activation.
pub struct CalendarDayContentFacts {
    pub date: CalendarDate,
    pub state: CalendarDayState,
    pub detail: Option<CalendarDayDetail>,
}
/// Measured native day control, independent of decorative layers.
#[derive(Clone)]
pub struct CalendarDayVisual {
    pub button_bounds: Option<Bounds<Pixels>>,
    pub date: CalendarDate,
    pub month: CalendarDate,
    pub row: usize,
    pub column: usize,
    pub state: CalendarDayState,
    pub bounds: Bounds<Pixels>,
}
#[derive(Clone)]
pub struct CalendarNavigationVisual {
    pub direction: CalendarNavigation,
    pub enabled: bool,
    pub bounds: Bounds<Pixels>,
}
#[derive(Clone, Copy)]
pub struct CalendarStripVisual {
    pub columns: f32,
    pub fill: bool,
    pub bounds: Bounds<Pixels>,
    pub weekday_bounds: Option<Bounds<Pixels>>,
    pub cell_size: Pixels,
    pub orientation: CalendarOrientation,
}
/// A prepared month strip; sticky weekday geometry is measured before it paints.
pub struct CalendarStripFrame {
    pub columns: f32,
    pub fill: bool,
    pub owner: ElementId,
    pub orientation: CalendarOrientation,
    pub content: AnyElement,
    pub weekday_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum CalendarFocusPresentation { Native, Layer }
/// A snapshot taken after native controls are measured in the current frame.
#[derive(Clone)]
pub struct CalendarVisualFacts {
    pub id: ElementId,
    pub bounds: Bounds<Pixels>,
    pub days: Vec<CalendarDayVisual>,
    pub navigation: Vec<CalendarNavigationVisual>,
    pub hovered: Option<CalendarDate>,
    pub hovered_navigation: Option<CalendarNavigation>,
    pub pressed: bool,
    pub value: CalendarValue,
    pub display_value: CalendarValue,
    pub focus_visible: Option<CalendarDayVisual>,
    pub strip: Option<CalendarStripVisual>,
}
type CalendarVisualLayer = Rc<dyn Fn(&CalendarVisualFacts, &mut Window, &mut App) -> AnyElement>;
type CalendarNavigationContent = Rc<dyn Fn(&ElementId, CalendarNavigation, Button, &mut Window, &mut App) -> AnyElement>;
/// Completion of the rendered caption/grid segments in the selected layout branch.
#[derive(Clone, Default)]
pub struct CalendarMonthCompletion {
    segments: Rc<RefCell<BTreeMap<String, bool>>>,
}
impl CalendarMonthCompletion {
    pub fn mark_pending(&self, segment: impl Into<String>) { self.segments.borrow_mut().insert(segment.into(), false); }
    pub fn mark_finished(&self, segment: impl Into<String>) { self.segments.borrow_mut().insert(segment.into(), true); }
    pub fn is_complete(&self) -> bool {
        let segments = self.segments.borrow();
        !segments.is_empty() && segments.values().all(|finished| *finished)
    }
}
#[derive(Clone, Copy)]
enum CalendarMonthLifetime {
    Timed(MotionDuration),
    Observed,
}
/// Read-only logical month size prepared before its caption and grid are prepainted.
#[derive(Clone)]
pub struct CalendarMonthSize(Rc<Cell<Option<gpui::Size<Pixels>>>>);
impl CalendarMonthSize {
    pub fn size(&self) -> Option<gpui::Size<Pixels>> { self.0.get() }
}
struct MeasureCalendarMonth {
    child: AnyElement,
    measured: CalendarMonthSize,
}
impl IntoElement for MeasureCalendarMonth {
    type Element = Self;
    fn into_element(self) -> Self { self }
}
impl gpui::Element for MeasureCalendarMonth {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        self.measured.0.set(Some(bounds.size));
        self.child.prepaint(window, cx);
    }
    fn paint(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.paint(window, cx);
    }
}
/// Prepared caption nodes; outgoing content has no input or accessibility registration.
pub struct CalendarCaptionFrame {
    pub first_month_size: CalendarMonthSize,
    pub month_size: CalendarMonthSize,
    pub fill: bool,
    pub owner: ElementId,
    pub id: ElementId,
    pub month: CalendarDate,
    pub previous_month: Option<CalendarDate>,
    pub direction: i32,
    pub axis: gpui::Axis,
    pub columns: f32,
    pub rows: usize,
    pub previous_rows: usize,
    pub single: bool,
    pub index: usize,
    pub count: NonZeroUsize,
    pub stride_rows: usize,
    pub current: AnyElement,
    pub previous: Option<AnyElement>,
    pub completion: Option<CalendarMonthCompletion>,
}
/// Prepared native grids retained across a controlled month change.
pub struct CalendarGridFrame {
    pub first_month_size: CalendarMonthSize,
    pub month_size: CalendarMonthSize,
    pub fill: bool,
    pub owner: ElementId,
    pub id: ElementId,
    pub month: CalendarDate,
    pub previous_month: Option<CalendarDate>,
    pub direction: i32,
    pub axis: gpui::Axis,
    pub columns: f32,
    pub rows: usize,
    pub previous_rows: usize,
    pub single: bool,
    pub index: usize,
    pub count: NonZeroUsize,
    pub stride_rows: usize,
    pub current: AnyElement,
    pub previous: Option<AnyElement>,
    pub completion: Option<CalendarMonthCompletion>,
}
#[derive(Clone)]
pub struct CalendarMonthMotion {
    lifetime: CalendarMonthLifetime,
    caption: Rc<dyn Fn(CalendarCaptionFrame, &mut Window, &mut App) -> AnyElement>,
    grid: Rc<dyn Fn(CalendarGridFrame, &mut Window, &mut App) -> AnyElement>,
    strip: Option<Rc<dyn Fn(CalendarStripFrame, &mut Window, &mut App) -> AnyElement>>,
}
impl CalendarMonthMotion {
    pub fn new(
        retention: MotionDuration,
        caption: impl Fn(CalendarCaptionFrame, &mut Window, &mut App) -> AnyElement + 'static,
        grid: impl Fn(CalendarGridFrame, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self { Self::with_lifetime(CalendarMonthLifetime::Timed(retention), caption, grid) }
    /// Retains the old month until all rendered segments report their final values.
    pub fn observed(
        caption: impl Fn(CalendarCaptionFrame, &mut Window, &mut App) -> AnyElement + 'static,
        grid: impl Fn(CalendarGridFrame, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self { Self::with_lifetime(CalendarMonthLifetime::Observed, caption, grid) }
    fn with_lifetime(
        lifetime: CalendarMonthLifetime,
        caption: impl Fn(CalendarCaptionFrame, &mut Window, &mut App) -> AnyElement + 'static,
        grid: impl Fn(CalendarGridFrame, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self { Self { lifetime, caption: Rc::new(caption), grid: Rc::new(grid), strip: None } }
    pub fn strip(mut self, strip: impl Fn(CalendarStripFrame, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.strip = Some(Rc::new(strip));
        self
    }

}

pub struct CalendarHeaderFacts {
    pub fill: bool,
    pub orientation: CalendarOrientation,
    pub count: NonZeroUsize,
    pub columns: f32,
}
/// Header placement and caption refinement resolved from the prepared viewport layout.
pub struct CalendarHeaderPresentation {
    pub layout: CalendarHeaderLayout,
    pub caption: StyleRefinement,
    pub previous: StyleRefinement,
    pub next: StyleRefinement,
}
/// Inert visual layers and a decorator around already wired native navigation buttons.
#[derive(Clone)]
pub struct CalendarPresentation {
    behind: CalendarVisualLayer,
    focus: CalendarFocusPresentation,
    above: CalendarVisualLayer,
    navigation: CalendarNavigationContent,
    navigation_icon: Option<Rc<dyn Fn(CalendarNavigation, CalendarOrientation) -> AnyElement>>,
    months: Option<CalendarMonthMotion>,
    header: Option<Rc<dyn Fn(CalendarHeaderFacts) -> CalendarHeaderPresentation>>,
}
impl CalendarPresentation {
    pub fn new(
        behind: impl Fn(&CalendarVisualFacts, &mut Window, &mut App) -> AnyElement + 'static,
        above: impl Fn(&CalendarVisualFacts, &mut Window, &mut App) -> AnyElement + 'static,
        navigation: impl Fn(&ElementId, CalendarNavigation, Button, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self { behind: Rc::new(behind), focus: CalendarFocusPresentation::Native, above: Rc::new(above), navigation: Rc::new(navigation), navigation_icon: None, months: None, header: None }
    }
    /// Paints focus in the presentation layer instead of deferring the complete day subtree.
    pub fn focus_in_presentation(mut self) -> Self {
        self.focus = CalendarFocusPresentation::Layer;
        self
    }
    pub fn navigation_icon(mut self, icon: impl Fn(CalendarNavigation, CalendarOrientation) -> AnyElement + 'static) -> Self {
        self.navigation_icon = Some(Rc::new(icon));
        self
    }
    pub fn month_motion(mut self, motion: CalendarMonthMotion) -> Self {
        self.months = Some(motion);
        self
    }
    pub fn header(mut self, header: impl Fn(CalendarHeaderFacts) -> CalendarHeaderPresentation + 'static) -> Self {
        self.header = Some(Rc::new(header));
        self
    }

}
#[derive(Default)]
struct Measurements {
    buttons: BTreeMap<CellKey, Bounds<Pixels>>,
    days: BTreeMap<CellKey, CalendarDayVisual>,
    navigation: BTreeMap<usize, CalendarNavigationVisual>,
    strip: Option<CalendarStripVisual>,
    weekday_bounds: Option<Bounds<Pixels>>,
}
/// Arranges controlled month panels within the calendar's available inline size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarOrientation {
    Horizontal,
    Vertical,
    Auto,
}
/// Presentation facts for the native month grid and its prewired controls.
#[derive(Clone)]
pub struct CalendarAppearance {
    pub root: StyleRefinement,
    pub months: StyleRefinement,
    pub month: StyleRefinement,
    pub header: StyleRefinement,
    pub caption: StyleRefinement,
    pub caption_select: SelectAppearance,
    pub weekday: StyleRefinement,
    /// Presentation of the sticky weekday row, separate from individual column headers.
    pub weekday_row: StyleRefinement,
    /// Additional presentation of the row-header week numbers.
    pub week_number: StyleRefinement,
    pub week: StyleRefinement,
    pub cell_size: Pixels,
    pub day: Rc<dyn Fn(CalendarDayState) -> StyleRefinement>,
    pub day_container: Rc<dyn Fn(CalendarDayState) -> StyleRefinement>,
    pub active: StyleRefinement,
    pub transition: Option<gpui::StyleTransition>,
    pub day_hover: Rc<dyn Fn(CalendarDayState) -> StyleRefinement>,
    pub day_focus: StyleRefinement,
    pub navigation: StyleRefinement,
    pub navigation_disabled: StyleRefinement,
    pub navigation_hover: StyleRefinement,
    pub navigation_focus: StyleRefinement,
    pub navigation_icon: Rc<dyn Fn(CalendarNavigation) -> AnyElement>,
}
impl Default for CalendarAppearance {
    fn default() -> Self {
        Self {
            root: StyleRefinement::default(),
            months: StyleRefinement::default().flex().gap(px(16.)),
            month: StyleRefinement::default().flex().flex_col(),
            header: StyleRefinement::default(),
            caption: StyleRefinement::default(),
            caption_select: SelectAppearance::new(
                |_| Default::default(),
                |_| div().into_any_element(),
            ),
            weekday: StyleRefinement::default(),
            weekday_row: StyleRefinement::default(),
            week_number: StyleRefinement::default(),
            week: StyleRefinement::default(),
            cell_size: px(32.),
            day: Rc::new(|_| StyleRefinement::default()),
            day_container: Rc::new(|_| StyleRefinement::default()),
            active: StyleRefinement::default(),
            transition: None,
            day_hover: Rc::new(|_| StyleRefinement::default()),
            day_focus: StyleRefinement::default(),
            navigation: StyleRefinement::default(),
            navigation_disabled: StyleRefinement::default(),
            navigation_hover: StyleRefinement::default(),
            navigation_focus: StyleRefinement::default(),
            navigation_icon: Rc::new(|direction| {
                div()
                    .child(match direction {
                        CalendarNavigation::Previous => "‹",
                        CalendarNavigation::Next => "›",
                    })
                    .into_any_element()
            }),
        }
    }
}
type ValueChange = Rc<dyn Fn(CalendarValue, CalendarChangeReason, &mut Window, &mut App)>;
type RangeCancel = Rc<dyn Fn(Option<CalendarRange>, &mut Window, &mut App)>;
type MonthChange = Rc<dyn Fn(CalendarDate, &mut Window, &mut App)>;
type DisabledDate = Rc<dyn Fn(CalendarDate) -> bool>;

#[derive(Clone)]
struct BookingRules {
    min_nights: u32,
    max_nights: Option<u32>,
    booked: DisabledDate,
    available: DisabledDate,
}
impl BookingRules {
    fn span_enabled(&self, start: CalendarDate, end: CalendarDate, enabled: &impl Fn(CalendarDate) -> bool) -> bool {
        let mut date = start;
        loop {
            if !(self.available)(date) || (self.booked)(date) || !enabled(date) { return false; }
            if date == end { return true; }
            let Some(next) = date.succ_opt() else { return false; };
            date = next;
        }
    }
    fn request(&self, value: CalendarValue, date: CalendarDate, required: bool, enabled: &impl Fn(CalendarDate) -> bool) -> CalendarValue {
        let CalendarValue::Range(range) = value else { return requested_value(value, date, required); };
        let Some(range) = range.filter(|range| range.end.is_none()) else {
            return CalendarValue::Range(Some(CalendarRange::new(date, None)));
        };
        if date == range.start && self.min_nights > 0 {
            return if required { value } else { CalendarValue::Range(None) };
        }
        let start = date.min(range.start);
        let end = date.max(range.start);
        let nights = (end - start).num_days();
        if nights < i64::from(self.min_nights)
            || self.max_nights.is_some_and(|max| nights > i64::from(max))
            || !self.span_enabled(start, end, enabled)
        {
            return CalendarValue::Range(Some(CalendarRange::new(date, None)));
        }
        CalendarValue::Range(Some(CalendarRange::new(start, Some(end))))
    }
}

fn month_start(date: CalendarDate) -> CalendarDate {
    date.with_day(1).expect("A valid date has a first day")
}
fn shift_month(date: CalendarDate, delta: i32) -> Option<CalendarDate> {
    if delta < 0 {
        date.checked_sub_months(Months::new(delta.unsigned_abs()))
    } else {
        date.checked_add_months(Months::new(delta as u32))
    }
}
fn weekday_offset(date: CalendarDate, first: CalendarWeekday) -> u32 {
    (date.weekday().num_days_from_monday() + 7 - first.num_days_from_monday()) % 7
}
fn requested_value(value: CalendarValue, date: CalendarDate, required: bool) -> CalendarValue {
    match value {
        CalendarValue::Single(selected) => {
            CalendarValue::Single(if selected == Some(date) && !required {
                None
            } else {
                Some(date)
            })
        }
        CalendarValue::Range(None) => {
            CalendarValue::Range(Some(CalendarRange::new(date, Some(date))))
        }
        CalendarValue::Range(Some(range)) => {
            let next = match range.end {
                None => CalendarRange::new(date.min(range.start), Some(date.max(range.start))),
                Some(end) if date == range.start && date == end && !required => {
                    return CalendarValue::Range(None);
                }
                Some(_) if date == range.start => CalendarRange::new(date, Some(date)),
                Some(end) if date == end => CalendarRange::new(date, Some(date)),
                Some(end) if date < range.start => CalendarRange::new(date, Some(end)),
                Some(_) => CalendarRange::new(range.start, Some(date)),
            };
            CalendarValue::Range(Some(next))
        }
    }
}
fn day_state(
    value: CalendarValue,
    date: CalendarDate,
    month: CalendarDate,
    today: CalendarDate,
    disabled: bool,
) -> CalendarDayState {
    let (selected, range_start, range_end, range_middle) = match value {
        CalendarValue::Single(selected) => (selected == Some(date), false, false, false),
        CalendarValue::Range(Some(range)) => {
            let selected = date >= range.start && range.end.is_some_and(|end| date <= end);
            (
                selected || date == range.start,
                date == range.start,
                range.end == Some(date),
                selected && date != range.start && range.end != Some(date),
            )
        }
        CalendarValue::Range(None) => (false, false, false, false),
    };
    CalendarDayState {
        selected,
        range_start,
        range_end,
        range_middle,
        today: date == today,
        outside: (date.year(), date.month()) != (month.year(), month.month()),
        disabled,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    PreviousDay,
    NextDay,
    PreviousWeek,
    NextWeek,
    WeekStart,
    WeekEnd,
    PreviousMonth,
    NextMonth,
    PreviousYear,
    NextYear,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct CalendarKey {
    command: Command,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct CancelRange;
struct KeyboardBindings;
impl gpui::Global for KeyboardBindings {}
fn install_keys(cx: &mut App) {
    if cx.has_global::<KeyboardBindings>() {
        return;
    }
    for (key, command) in [
        ("left", Command::PreviousDay),
        ("right", Command::NextDay),
        ("up", Command::PreviousWeek),
        ("down", Command::NextWeek),
        ("home", Command::WeekStart),
        ("end", Command::WeekEnd),
        ("pageup", Command::PreviousMonth),
        ("pagedown", Command::NextMonth),
        ("shift-pageup", Command::PreviousYear),
        ("shift-pagedown", Command::NextYear),
        ("shift-left", Command::PreviousMonth),
        ("shift-right", Command::NextMonth),
        ("shift-up", Command::PreviousYear),
        ("shift-down", Command::NextYear),
    ] {
        cx.bind_keys([gpui::KeyBinding::new(
            key,
            CalendarKey { command },
            Some("KinuCalendarDay"),
        )]);
    }
    cx.bind_keys([gpui::KeyBinding::new("escape", CancelRange, Some("KinuCalendarPendingRange"))]);
    cx.set_global(KeyboardBindings);
}
#[derive(Clone)]
struct Rules {
    count: NonZeroUsize,
    value: CalendarValue,
    month: CalendarDate,
    first: CalendarWeekday,
    min: CalendarDate,
    max: CalendarDate,
    disabled: bool,
    disabled_date: DisabledDate,
    booking: Option<BookingRules>,
    required: bool,
    nav_min: CalendarDate,
    nav_max: CalendarDate,
    change: Option<ValueChange>,
    month_change: Option<MonthChange>,
}
impl Rules {
    fn last_month(&self) -> CalendarDate {
        shift_month(
            self.month,
            i32::try_from(self.count.get() - 1).expect("Calendar month count fits i32"),
        )
        .expect("Calendar last displayed month is representable")
    }
    fn contains_month(&self, date: CalendarDate) -> bool {
        let month = month_start(date);
        month >= self.month && month <= self.last_month()
    }
    fn cell_key(&self, date: CalendarDate) -> CellKey {
        CellKey {
            month: month_start(date).clamp(self.month, self.last_month()),
            date,
        }
    }
    fn viewport_enabled(&self, first: CalendarDate) -> bool {
        self.month_enabled(first)
            && shift_month(
                first,
                i32::try_from(self.count.get() - 1).expect("Month count fits i32"),
            )
            .is_some_and(|last| self.month_enabled(last))
    }
    fn first_for_panel(&self, panel: CalendarDate, index: usize) -> CalendarDate {
        shift_month(panel, -i32::try_from(index).expect("Panel index fits i32"))
            .expect("Calendar first panel month is representable")
    }
    fn first_for_focus(&self, date: CalendarDate) -> CalendarDate {
        if month_start(date) < self.month {
            month_start(date)
        } else {
            self.first_for_panel(month_start(date), self.count.get() - 1)
        }
    }

    fn navigation_end(&self) -> CalendarDate {
        shift_month(month_start(self.nav_max), 1)
            .and_then(|date| date.pred_opt())
            .unwrap_or(CalendarDate::MAX)
    }
    fn visible_date(&self, date: CalendarDate) -> bool {
        date >= self.nav_min && date <= self.navigation_end()
    }
    fn enabled(&self, date: CalendarDate) -> bool {
        !self.disabled
            && date >= self.min
            && date <= self.max
            && self.visible_date(date)
            && !(self.disabled_date)(date)
            && self.booking.as_ref().is_none_or(|booking| !(booking.booked)(date) && (booking.available)(date))
    }
    fn display_value(&self, preview: Option<CalendarDate>) -> CalendarValue {
        match (self.value, &self.booking, preview) {
            (CalendarValue::Range(Some(range)), Some(booking), Some(end)) if range.end.is_none()
                && booking.span_enabled(range.start.min(end), range.start.max(end), &|date| self.enabled(date)) => {
                CalendarValue::Range(Some(CalendarRange::new(range.start.min(end), Some(range.start.max(end)))))
            }
            _ => self.value,
        }
    }
    fn select(
        &self,
        date: CalendarDate,
        reason: CalendarChangeReason,
        runtime: &Entity<Runtime>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.enabled(date) {
            return;
        }
        let value = self.booking.as_ref().map_or_else(
            || requested_value(self.value, date, self.required),
            |booking| booking.request(self.value, date, self.required, &|date| self.enabled(date)),
        );
        if value != self.value {
            if self.booking.is_some() {
                runtime.update(cx, |runtime, _| {
                    if matches!(value, CalendarValue::Range(Some(range)) if range.end.is_none())
                        && !matches!(self.value, CalendarValue::Range(Some(range)) if range.end.is_none()) {
                        runtime.before_pick = Some(self.value);
                    }
                    runtime.preview = None;
                });
            }
            if let Some(change) = &self.change {
                change(value, reason, window, cx);
            }
        }
    }
    fn month_enabled(&self, month: CalendarDate) -> bool {
        let start = month_start(month);
        let end = shift_month(start, 1)
            .and_then(|date| date.pred_opt())
            .unwrap_or(CalendarDate::MAX);
        !self.disabled
            && start <= self.max
            && end >= self.min
            && start >= self.nav_min
            && start <= self.nav_max
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CellKey {
    month: CalendarDate,
    date: CalendarDate,
}
enum DayHover {
    Enter(CalendarDate),
    Leave(CalendarDate),
}
fn hover_target(current: Option<CalendarDate>, change: DayHover) -> Option<CalendarDate> {
    match change {
        DayHover::Enter(date) => Some(date),
        DayHover::Leave(date) if current == Some(date) => None,
        DayHover::Leave(_) => current,
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct CalendarViewport {
    month: CalendarDate,
    count: NonZeroUsize,
}
#[derive(Clone, Copy)]
struct RetainedMonth {
    month: CalendarDate,
    expires: Instant,
}
fn retained_month(
    previous: CalendarViewport,
    current: CalendarViewport,
    retained: Option<RetainedMonth>,
    retention: Option<MotionDuration>,
    now: Instant,
) -> Option<RetainedMonth> {
    let retention = retention.filter(|duration| !duration.is_zero())?;
    if previous.count != current.count { return None; }
    if previous.month != current.month {
        return Some(RetainedMonth { month: previous.month, expires: now + retention });
    }
    retained.filter(|retained| retained.expires > now)
}
struct Runtime {
    viewport: CalendarViewport,
    retained: Option<RetainedMonth>,
    completion: Option<CalendarMonthCompletion>,
    month_open: BTreeMap<CalendarDate, bool>,
    year_open: BTreeMap<CalendarDate, bool>,
    focused: Option<CalendarDate>,
    pending: Option<CalendarDate>,
    handles: BTreeMap<CellKey, FocusHandle>,
    preview: Option<CalendarDate>,
    hovered: Option<CalendarDate>,
    hovered_navigation: Option<CalendarNavigation>,
    pressed: bool,
    navigation_focus: [FocusHandle; 2],
    before_pick: Option<CalendarValue>,
}
fn command_target(
    from: CalendarDate,
    command: Command,
    first: CalendarWeekday,
) -> Option<CalendarDate> {
    match command {
        Command::PreviousDay => from.pred_opt(),
        Command::NextDay => from.succ_opt(),
        Command::PreviousWeek => from.checked_sub_signed(Duration::days(7)),
        Command::NextWeek => from.checked_add_signed(Duration::days(7)),
        Command::WeekStart => {
            from.checked_sub_signed(Duration::days(weekday_offset(from, first) as i64))
        }
        Command::WeekEnd => {
            from.checked_add_signed(Duration::days((6 - weekday_offset(from, first)) as i64))
        }
        Command::PreviousMonth => shift_month(from, -1),
        Command::NextMonth => shift_month(from, 1),
        Command::PreviousYear => shift_month(from, -12),
        Command::NextYear => shift_month(from, 12),
    }
}
fn navigate(
    runtime: &Entity<Runtime>,
    rules: &Rules,
    from: CalendarDate,
    command: Command,
    window: &mut Window,
    cx: &mut App,
) {
    if rules.disabled {
        return;
    }
    let minimum = rules.min.max(rules.nav_min);
    let maximum = rules.max.min(rules.navigation_end());
    if minimum > maximum {
        return;
    }
    let Some(candidate) = command_target(from, command, rules.first) else {
        return;
    };
    let mut target = candidate.clamp(minimum, maximum);
    let mut found = false;
    for _ in 0..=365 {
        if rules.enabled(target) {
            found = true;
            break;
        }
        let Some(next) = command_target(target, command, rules.first) else {
            return;
        };
        let next = next.clamp(minimum, maximum);
        if next == target {
            return;
        }
        target = next;
    }
    if !found {
        return;
    }
    let month_changed = !rules.contains_month(target);
    if month_changed {
        if !rules.viewport_enabled(rules.first_for_focus(target)) {
            return;
        }
        let Some(change) = &rules.month_change else {
            return;
        };
        change(rules.first_for_focus(target), window, cx);
    }
    runtime.update(cx, |runtime, cx| {
        if rules.booking.is_some() && matches!(rules.value, CalendarValue::Range(Some(range)) if range.end.is_none()) {
            runtime.preview = Some(target);
        }
        if month_changed {
            runtime.pending = Some(target);
        } else {
            runtime.focused = Some(target);
        }
        if !month_changed {
            if let Some(focus) = runtime.handles.get(&rules.cell_key(target)) {
                focus.focus(window, cx);
            }
        }
        cx.notify();
    });
}

/// A controlled calendar. Rendering and native input rules remain in this primitive.
#[derive(IntoElement)]
pub struct Calendar {
    count: NonZeroUsize,
    fill: bool,
    orientation: CalendarOrientation,
    caption_layout: CalendarCaptionLayout,
    id: ElementId,
    value: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
    first: CalendarWeekday,
    show_outside: bool,
    week_numbers: bool,
    min: CalendarDate,
    max: CalendarDate,
    disabled: bool,
    required: bool,
    disabled_date: DisabledDate,
    booking: Option<BookingRules>,
    change: Option<ValueChange>,
    range_cancel: Option<RangeCancel>,
    month_change: Option<MonthChange>,
    appearance: CalendarAppearance,
    header_layout: CalendarHeaderLayout,
    presentation: Option<CalendarPresentation>,
    day_content: Option<Rc<dyn Fn(CalendarDayContentFacts, &mut Window, &mut App) -> AnyElement>>,
    day_underlay: Option<Rc<dyn Fn(CalendarDate, CalendarDayState, &mut Window, &mut App) -> AnyElement>>,
    day_detail: Option<Rc<dyn Fn(CalendarDate, CalendarDayState, &mut Window, &mut App) -> Option<CalendarDayDetail>>>,
    style: StyleRefinement,
}
impl Calendar {
    pub fn new(
        id: impl Into<ElementId>,
        value: CalendarValue,
        month: CalendarDate,
        today: CalendarDate,
    ) -> Self {
        Self {
            caption_layout: CalendarCaptionLayout::Label,
            count: NonZeroUsize::new(1).expect("One month"),
            fill: false,
            orientation: CalendarOrientation::Horizontal,
            id: id.into(),
            value,
            month: month_start(month),
            today,
            first: CalendarWeekday::Sun,
            show_outside: true,
            week_numbers: false,
            min: CalendarDate::MIN,
            max: CalendarDate::MAX,
            disabled: false,
            required: false,
            disabled_date: Rc::new(|_| false),
            booking: None,
            change: None,
            range_cancel: None,
            month_change: None,
            appearance: CalendarAppearance::default(),
            header_layout: CalendarHeaderLayout::Split,
            presentation: None,
            day_content: None,
            day_underlay: None,
            day_detail: None,
            style: StyleRefinement::default(),
        }
    }
    /// Starts a fresh open range after a complete selection; the next activation closes it.
    pub fn restart_range_on_select(mut self) -> Self {
        self.booking = Some(self.booking.unwrap_or(BookingRules {
            min_nights: 0,
            max_nights: None,
            booked: Rc::new(|_| false),
            available: Rc::new(|_| true),
        }));
        self
    }
    /// Restricts completed range lengths in nights, retaining an open range on rejection.
    pub fn range_nights(self, min: u32, max: Option<u32>) -> Self {
        assert!(max.is_none_or(|max| max >= min), "Calendar range nights: minimum {min} exceeds maximum {max:?}");
        let mut calendar = self.restart_range_on_select();
        let booking = calendar.booking.as_mut().expect("Booking rules initialized");
        booking.min_nights = min;
        booking.max_nights = max;
        calendar
    }
    /// Marks booked dates as unavailable and prevents a range crossing them.
    pub fn booked_dates(self, booked: impl Fn(CalendarDate) -> bool + 'static) -> Self {
        let mut calendar = self.restart_range_on_select();
        calendar.booking.as_mut().expect("Booking rules initialized").booked = Rc::new(booked);
        calendar
    }
    /// Allows only matching dates and prevents a range crossing an unavailable date.
    pub fn available_dates(self, available: impl Fn(CalendarDate) -> bool + 'static) -> Self {
        let mut calendar = self.restart_range_on_select();
        calendar.booking.as_mut().expect("Booking rules initialized").available = Rc::new(available);
        calendar
    }
    /// Returns the caller-owned value used to prepare presentation.
    pub fn selected_value(&self) -> CalendarValue { self.value }
    /// Auto follows the calendar's parent-constrained inline size.
    pub fn orientation(mut self, orientation: CalendarOrientation) -> Self {
        self.orientation = orientation;
        self
    }
    /// Distributes day columns across the available parent width, capped at the cell height.
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }
    pub fn number_of_months(mut self, count: NonZeroUsize) -> Self {
        self.count = count;
        self
    }
    pub fn caption_layout(mut self, layout: CalendarCaptionLayout) -> Self {
        if let CalendarCaptionLayout::Dropdown {
            start_year,
            end_year,
        } = layout
        {
            assert!(
                start_year <= end_year,
                "Calendar caption year range: {start_year} exceeds {end_year}"
            );
            assert!(
                CalendarDate::from_ymd_opt(start_year, 1, 1).is_some()
                    && CalendarDate::from_ymd_opt(end_year, 12, 31).is_some(),
                "Calendar caption years must be representable dates"
            );
            assert!(
                self.month.year() >= start_year && self.month.year() <= end_year,
                "Calendar visible year {} is outside caption range {start_year}..={end_year}",
                self.month.year()
            );
        }
        self.caption_layout = layout;
        self
    }
    pub fn appearance(mut self, appearance: CalendarAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    /// Adds measured inert layers without replacing native controls or input rules.
    pub fn presentation(mut self, presentation: CalendarPresentation) -> Self {
        self.presentation = Some(presentation);
        self
    }
    /// Changes visual placement without changing navigation or focus ownership.
    pub fn header_layout(mut self, layout: CalendarHeaderLayout) -> Self {
        self.header_layout = layout;
        self
    }
    /// Supplies visual day content inside the native prewired day control.
    pub fn day_content(
        mut self,
        content: impl Fn(CalendarDate, CalendarDayState, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.day_content = Some(Rc::new(move |facts, window, cx| {
            let number = content(facts.date, facts.state, window, cx);
            match facts.detail {
                Some(detail) => div().size_full().flex().flex_col().items_center().justify_center().child(number).child(detail.into_content()).into_any_element(),
                None => number,
            }
        }));
        self
    }
    /// Replaces day content with a composition of prepared native description content.
    /// The last day_content or prepared_day_content call owns this content setting.
    pub fn prepared_day_content(
        mut self,
        content: impl Fn(CalendarDayContentFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.day_content = Some(Rc::new(content));
        self
    }
    /// Supplies a noninteractive layer below each day without changing native hit testing.
    pub fn day_underlay(
        mut self,
        content: impl Fn(CalendarDate, CalendarDayState, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.day_underlay = Some(Rc::new(content));
        self
    }
    /// Supplies a detail line beneath the date number inside its native control.
    pub fn day_detail(
        mut self,
        content: impl Fn(CalendarDate, CalendarDayState, &mut Window, &mut App) -> Option<CalendarDayDetail> + 'static,
    ) -> Self {
        self.day_detail = Some(Rc::new(content));
        self
    }
    /// Overrides the cell dimensions while preserving date-number typography.
    pub fn cell_size(mut self, size: Pixels) -> Self {
        assert!(f32::from(size).is_finite() && size > px(0.), "Calendar: finite positive cell size required, got {size:?}");
        self.appearance.cell_size = size;
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(CalendarValue, CalendarChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    /// Reports cancellation separately from selection; without this callback on_change restores the value.
    pub fn on_range_cancel(
        mut self,
        cancel: impl Fn(Option<CalendarRange>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.range_cancel = Some(Rc::new(cancel));
        self
    }
    pub fn on_month_change(
        mut self,
        change: impl Fn(CalendarDate, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.month_change = Some(Rc::new(change));
        self
    }
    pub fn first_weekday(mut self, weekday: CalendarWeekday) -> Self {
        self.first = weekday;
        self
    }
    /// Adds ISO week numbers and starts weeks on Monday.
    pub fn show_week_numbers(mut self) -> Self {
        self.week_numbers = true;
        self.first = CalendarWeekday::Mon;
        self
    }
    pub fn show_outside_days(mut self, show: bool) -> Self {
        self.show_outside = show;
        self
    }
    pub fn min_date(mut self, min: CalendarDate) -> Self {
        self.min = min;
        self
    }
    pub fn max_date(mut self, max: CalendarDate) -> Self {
        self.max = max;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }
    pub fn disabled_dates(mut self, disabled: impl Fn(CalendarDate) -> bool + 'static) -> Self {
        self.disabled_date = Rc::new(disabled);
        self
    }
}
impl Styled for Calendar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl Calendar {
    fn day_cell(&self, p: &CalendarAppearance) -> gpui::Div {
        let cell = div().relative().flex().items_center().justify_center();
        if self.fill {
            cell.flex_1().min_w(px(0.)).h_full().max_h(p.cell_size)
        } else {
            cell.size(p.cell_size)
        }
    }
    fn weekday_row(&self, p: &CalendarAppearance) -> gpui::Stateful<gpui::Div> {
        let mut weekdays = div().id("calendar-weekdays").role(Role::Row).flex();
        if self.week_numbers {
            let mut heading = div().id("calendar-week-number-heading").role(Role::ColumnHeader).aria_label("Week number").w(p.cell_size * 0.75).flex_shrink_0();
            heading.style().refine(&p.weekday);
            weekdays = weekdays.child(heading);
        }
        for offset in 0..7 {
            let day = self.first.num_days_from_monday() as usize + offset;
            let label = [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ][day % 7];
            let mut weekday = div()
                .id(("weekday", offset))
                .role(Role::ColumnHeader)
                .aria_label(label)
                .w(p.cell_size)
                .text_center()
                .child(&label[..2]);
            weekday.style().refine(&p.weekday);
            if self.fill { weekday = weekday.w_auto().min_w(px(0.)).flex_1(); }
            weekdays = weekdays.child(weekday);
        }
        if self.fill { weekdays = weekdays.w_full().min_w(px(0.)); }
        weekdays
    }
    fn months_panel(
        &self,
        orientation: CalendarOrientation,
        panels: &[(CalendarDate, Vec<Option<CalendarDate>>)],
        rules: &Rules,
        p: &CalendarAppearance,
        runtime: &Entity<Runtime>,
        measurements: &Rc<RefCell<Measurements>>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let mut months = div().flex().items_start();
        months.style().refine(&p.months);
        if self.fill { months = months.w_full().min_w(px(0.)); }
        let weekday_bounds = Rc::new(Cell::new(None));
        let first_month_size = CalendarMonthSize(Rc::new(Cell::new(None)));
        if orientation == CalendarOrientation::Vertical { months = months.flex_col().gap(px(16.)); }
        for (index, (month, dates)) in panels.iter().enumerate() {
            months = months.child(self.month_panel(*month, index, orientation, dates, rules, p, runtime, measurements, &first_month_size, window, cx));
        }
        let content = match self.presentation.as_ref().and_then(|presentation| presentation.months.as_ref()).and_then(|motion| motion.strip.as_ref()) {
            Some(strip) => {
                let visual = measurements.clone();
                let cell_size = p.cell_size;
                let fill = self.fill;
                let columns = 7. + if self.week_numbers { 0.75 } else { 0. };
                let weekdays = weekday_bounds.clone();
                let content = strip(CalendarStripFrame { columns: 7. + if self.week_numbers { 0.75 } else { 0. }, fill: self.fill, owner: self.id.clone(), orientation, content: months.into_any_element(), weekday_bounds: weekday_bounds.clone() }, window, cx);
                crate::popup::ObserveBounds::new(content, move |bounds, window, _| {
                    visual.borrow_mut().strip = Some(CalendarStripVisual { columns, fill, bounds: window.element_to_window(bounds), weekday_bounds: weekdays.get(), cell_size, orientation });
                }).into_any_element()
            }
            None => months.into_any_element(),
        };
        if orientation == CalendarOrientation::Vertical {
            let mut weekdays = self.weekday_row(p).sticky().top(px(0.)).pointer_events(false);
            weekdays.style().refine(&p.weekday_row);
            let measured = measurements.clone();
            let weekdays = weekdays.on_prepainted(move |bounds, window, _| {
                let bounds = window.element_to_window(bounds);
                weekday_bounds.set(Some(bounds));
                measured.borrow_mut().weekday_bounds = Some(bounds);
            });
            div().flex().flex_col().gap(px(16.))
                .when(self.fill, |strip| strip.w_full().min_w(px(0.)))
                .child(crate::DecorativeElement::new(weekdays))
                .child(content).into_any_element()
        } else { content }
    }
    fn panel_rows(&self, first: CalendarDate, index: usize, orientation: CalendarOrientation) -> usize {
        if orientation == CalendarOrientation::Horizontal && self.count.get() > 1 {
            (0..self.count.get()).map(|index| month_dates(shift_month(first, index as i32).expect("Validated viewport"), self.first).len() / 7).max().expect("Calendar has a month")
        } else { month_dates(shift_month(first, index as i32).expect("Validated viewport"), self.first).len() / 7 }
    }
    fn month_panel(
        &self,
        month: CalendarDate,
        panel_index: usize,
        orientation: CalendarOrientation,
        dates: &[Option<CalendarDate>],
        rules: &Rules,
        p: &CalendarAppearance,
        runtime: &Entity<Runtime>,
        measurements: &Rc<RefCell<Measurements>>,
        first_month_size: &CalendarMonthSize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let month_size = if panel_index == 0 { first_month_size.clone() } else { CalendarMonthSize(Rc::new(Cell::new(None))) };
        let mut header = div().flex().items_center().justify_between();
        header.style().refine(&p.header);
        if self.fill {
            header = header.w_full().min_w(px(0.));
            if self.week_numbers { header = header.pl(p.cell_size * 0.75); }
        }
        let header_presentation = self.presentation.as_ref().and_then(|presentation| presentation.header.as_ref()).map_or_else(|| CalendarHeaderPresentation { layout: self.header_layout, caption: StyleRefinement::default(), previous: StyleRefinement::default(), next: StyleRefinement::default() }, |header| header(CalendarHeaderFacts { fill: self.fill, orientation, count: self.count, columns: 7. + if self.week_numbers { 0.75 } else { 0. } }));
        let trailing = header_presentation.layout == CalendarHeaderLayout::Trailing;
        for direction in [CalendarNavigation::Previous, CalendarNavigation::Next] {
            if (direction == CalendarNavigation::Previous && trailing)
                || (direction == CalendarNavigation::Next && !trailing)
            {
                let caption = month.format("%B %Y").to_string();
                let mut label = div()
                    .id("calendar-caption")
                    .role(Role::Heading)
                    .aria_level(2)
                    .aria_label(caption.clone())
                    .child(caption)
                    .flex_1()
                    .text_center();
                if trailing {
                    label = label.text_left();
                }
                label.style().refine(&p.caption);
                label.style().refine(&header_presentation.caption);
                let announcement =
                    crate::live_region::LiveRegion(label, gpui::accesskit::Live::Polite);
                match self.caption_layout {
                    CalendarCaptionLayout::Label => {
                        let caption = if let Some(motion) = self.presentation.as_ref().and_then(|presentation| presentation.months.as_ref()) {
                            let previous_month = runtime.read(cx).retained.and_then(|retained| shift_month(retained.month, panel_index as i32));
                            let previous = previous_month.filter(|previous| !rules.contains_month(*previous)).map(|previous| {
                                let mut label = div().flex_1().text_center().child(previous.format("%B %Y").to_string());
                                if trailing { label = label.text_left(); }
                                label.style().refine(&p.caption);
                                label.style().refine(&header_presentation.caption);
                                crate::popup::InertContent { child: label.into_any_element() }.into_any_element()
                            });
                            (motion.caption)(CalendarCaptionFrame {
                                first_month_size: first_month_size.clone(),
                                month_size: month_size.clone(),
                                fill: self.fill,
                                owner: self.id.clone(), id: format!("calendar-{:?}-caption-{panel_index}", self.id).into(), month, previous_month,
                                direction: previous_month.map_or(0, |previous| if month > previous { 1 } else { -1 }),
                                axis: if orientation == CalendarOrientation::Vertical { gpui::Axis::Vertical } else { gpui::Axis::Horizontal },
                                columns: 7. + if self.week_numbers { 0.75 } else { 0. },
                                rows: self.panel_rows(rules.month, panel_index, orientation),
                                previous_rows: runtime.read(cx).retained.map_or_else(|| self.panel_rows(rules.month, panel_index, orientation), |retained| self.panel_rows(retained.month, panel_index, orientation)),
                                single: self.count.get() == 1, index: panel_index, count: self.count,
                                stride_rows: runtime.read(cx).retained.map_or_else(|| self.panel_rows(rules.month, 0, orientation), |retained| self.panel_rows(retained.month, 0, orientation)),
                                current: announcement.into_any_element(), previous, completion: runtime.read(cx).completion.clone(),
                            }, window, cx)
                        } else { announcement.into_any_element() };
                        header = header.child(caption);
                    }
                    CalendarCaptionLayout::Dropdown {
                        start_year,
                        end_year,
                    } => {
                        let rt = runtime.clone();
                        let request = Rules::clone(rules);
                        let mut month_select = Select::new(
                            "caption-month",
                            Selection::Single(Some(month.month())),
                            runtime
                                .read(cx)
                                .month_open
                                .get(&month)
                                .copied()
                                .unwrap_or(false),
                        )
                        .accessibility_label("Month")
                        .disabled(self.disabled)
                        .on_open_change(move |open, _, _, cx| {
                            rt.update(cx, |rt, cx| {
                                rt.month_open.insert(month, open);
                                cx.notify();
                            })
                        });
                        for month_number in 1..=12 {
                            let target = self
                                .month
                                .with_month(month_number)
                                .expect("Month number1..=12");
                            let name = target.format("%b").to_string();
                            month_select = month_select.item(
                                SelectItem::new(
                                    ("month", month_number as usize),
                                    month_number,
                                    name,
                                )
                                .disabled(!rules.month_enabled(target)),
                            );
                        }
                        month_select =
                            month_select.on_value_change(move |selection, _, window, cx| {
                                if let Selection::Single(Some(selected_month)) = selection {
                                    let target = month
                                        .with_month(*selected_month)
                                        .expect("Rendered month number");
                                    let target = request.first_for_panel(target, panel_index);
                                    if request.viewport_enabled(target) {
                                        if let Some(change) = &request.month_change {
                                            change(target, window, cx);
                                        }
                                    }
                                }
                            });
                        let rt = runtime.clone();
                        let request = Rules::clone(rules);
                        let mut year_select = Select::new(
                            "caption-year",
                            Selection::Single(Some(month.year())),
                            runtime
                                .read(cx)
                                .year_open
                                .get(&month)
                                .copied()
                                .unwrap_or(false),
                        )
                        .accessibility_label("Year")
                        .disabled(self.disabled)
                        .on_open_change(move |open, _, _, cx| {
                            rt.update(cx, |rt, cx| {
                                rt.year_open.insert(month, open);
                                cx.notify();
                            })
                        });
                        for year in start_year..=end_year {
                            year_select = year_select.item(
                                SelectItem::new(("year", year as usize), year, year.to_string())
                                    .disabled(self.disabled),
                            );
                        }
                        year_select =
                            year_select.on_value_change(move |selection, _, window, cx| {
                                if let Selection::Single(Some(year)) = selection {
                                    let target =
                                        month.with_year(*year).expect("Calendar caption year");
                                    let target = request.first_for_panel(target, panel_index);
                                    if request.viewport_enabled(target) {
                                        if let Some(change) = &request.month_change {
                                            change(target, window, cx);
                                        }
                                    }
                                }
                            });
                        month_select = month_select.appearance(p.caption_select.clone());
                        year_select = year_select.appearance(p.caption_select.clone());
                        let mut caption = div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .flex_1()
                            .child(month_select)
                            .child(year_select);
                        caption.style().refine(&p.caption);
                        header = header.child(crate::live_region::LiveRegion(
                            caption
                                .id("calendar-caption")
                                .role(Role::Heading)
                                .aria_level(2)
                                .aria_label(month.format("%B %Y").to_string()),
                            gpui::accesskit::Live::Polite,
                        ));
                    }
                }
            }
            let grouped = orientation == CalendarOrientation::Vertical && self.presentation.as_ref().is_some_and(|presentation| presentation.header.is_some());
            if (grouped && panel_index > 0) || (!grouped && ((direction == CalendarNavigation::Previous && panel_index > 0)
                || (direction == CalendarNavigation::Next && panel_index + 1 < self.count.get())))
            {
                header = header.child(div().size(p.cell_size));
                continue;
            }
            let month = shift_month(
                rules.month,
                if direction == CalendarNavigation::Previous {
                    -1
                } else {
                    1
                },
            );
            let enabled = month.is_some_and(|month| rules.viewport_enabled(month));
            let callback = rules.month_change.clone();
            let mut nav = Button::new(match direction {
                CalendarNavigation::Previous => "calendar-prev",
                CalendarNavigation::Next => "calendar-next",
            })
            .accessibility_label(match direction {
                CalendarNavigation::Previous => "Previous month",
                CalendarNavigation::Next => "Next month",
            })
            .disabled(!enabled)
            .flex()
            .items_center()
            .justify_center()
            .size(p.cell_size)
            .child(match self.presentation.as_ref().and_then(|presentation| presentation.navigation_icon.as_ref()) { Some(icon) => icon(direction, orientation), None => (p.navigation_icon)(direction) })
            .hover(|_| p.navigation_hover.clone())
            .active(|_| p.active.clone())
            .disabled_style(|_| p.navigation_disabled.clone())
            .focus_visible(|_| p.navigation_focus.clone())
            .on_click(move |_, window, cx| {
                if let (Some(month), Some(callback)) = (month, &callback) {
                    callback(month, window, cx);
                }
            });
            nav.style().refine(&p.navigation);
            if self.fill { nav = nav.w_full().h_auto().aspect_ratio(1.).max_w(p.cell_size).max_h(p.cell_size); }
            if let Some(transition) = &p.transition {
                nav = nav.transition(transition.clone());
            }
            if let Some(presentation) = &self.presentation {
                nav = nav.track_focus(&runtime.read(cx).navigation_focus[usize::from(direction == CalendarNavigation::Next)]);
                let measure = measurements.clone();
                let button_layout = Rc::new(Cell::new(None));
                nav = nav.capture_layout(button_layout.clone());
                let rt = runtime.clone();
                let content = (presentation.navigation)(&self.id, direction, nav, window, cx);
                let mut wrapper = div().id(("calendar-navigation-slot", panel_index * 2 + usize::from(direction == CalendarNavigation::Next)))
                    .child(content)
                    .on_hover(move |entered, _, cx| {
                        rt.update(cx, |runtime, cx| {
                            let next = if *entered && enabled { Some(direction) } else if runtime.hovered_navigation == Some(direction) { None } else { runtime.hovered_navigation };
                            if runtime.hovered_navigation != next {
                                runtime.hovered_navigation = next;
                                cx.notify();
                            }
                        });
                    });
                if self.fill { wrapper = wrapper.w(gpui::relative(1. / 7.)).h(p.cell_size).flex_shrink_0().flex().items_center().justify_center(); }
                wrapper.style().refine(if direction == CalendarNavigation::Previous { &header_presentation.previous } else { &header_presentation.next });
                header = header.child(wrapper.on_prepainted(move |_, window, _| {
                    let layout = button_layout.get().expect("Calendar navigation button must register its current layout before the prepared snapshot");
                    let bounds = window.layout_bounds(layout);
                    measure.borrow_mut().navigation.insert(panel_index * 2 + usize::from(direction == CalendarNavigation::Next), CalendarNavigationVisual { direction, enabled, bounds: window.element_to_window(bounds) });
                }));
            } else if self.fill {
                header = header.child(div().w(gpui::relative(1. / 7.)).h(p.cell_size).flex_shrink_0().flex().items_center().justify_center().child(nav));
            } else {
                header = header.child(nav);
            }
        }
        let grid = self.month_grid(month, orientation, dates, rules, p, runtime, measurements, window, cx);
        let grid = if let Some(motion) = self.presentation.as_ref().and_then(|presentation| presentation.months.as_ref()) {
            let previous_view = runtime.read(cx).retained.map(|retained| retained.month);
            let previous_month = previous_view.and_then(|previous| shift_month(previous, panel_index as i32));
            let mut previous_rules = rules.clone();
            if let Some(previous) = previous_view { previous_rules.month = previous; }
            let old_dates = previous_month.map(|month| month_dates(month, self.first));
            let rows = self.panel_rows(rules.month, panel_index, orientation);
            let previous_rows = previous_view.map_or(rows, |previous| self.panel_rows(previous, panel_index, orientation));
            let previous = previous_month.zip(old_dates.as_ref()).filter(|(month, _)| !rules.contains_month(*month)).map(|(month, dates)| {
                let detached = Rc::new(RefCell::new(Measurements::default()));
                crate::popup::InertContent { child: self.month_grid(month, orientation, dates, &previous_rules, p, runtime, &detached, window, cx).into_any_element() }.into_any_element()
            });
            (motion.grid)(CalendarGridFrame {
                                first_month_size: first_month_size.clone(),
                month_size: month_size.clone(),
                fill: self.fill,
                owner: self.id.clone(), id: format!("calendar-{:?}-grid-{panel_index}", self.id).into(), month, previous_month,
                direction: previous_month.map_or(0, |previous| if month > previous { 1 } else { -1 }),
                axis: if orientation == CalendarOrientation::Vertical { gpui::Axis::Vertical } else { gpui::Axis::Horizontal },
                columns: 7. + if self.week_numbers { 0.75 } else { 0. }, rows, previous_rows,
                single: self.count.get() == 1, index: panel_index, count: self.count,
                stride_rows: previous_view.map_or_else(|| self.panel_rows(rules.month, 0, orientation), |previous| self.panel_rows(previous, 0, orientation)),
                current: grid.into_any_element(), previous, completion: runtime.read(cx).completion.clone(),
            }, window, cx)
        } else { grid.into_any_element() };
        let id = if self.presentation.as_ref().is_some_and(|presentation| presentation.months.is_some()) { ("calendar-month-slot", panel_index).into() } else { ElementId::from(("calendar-month", month.num_days_from_ce() as usize)) };
        let mut panel = div()
            .id(id)
            .flex()
            .flex_col()
            .flex_none()
            .child(header)
            .child(grid);
        panel.style().refine(&p.month);
        if self.fill {
            panel = panel.min_w(px(0.));
            panel = if orientation == CalendarOrientation::Horizontal {
                panel.flex_1()
            } else {
                panel.w_full()
            };
        }
        if self.fill {
            MeasureCalendarMonth { child: panel.into_any_element(), measured: month_size }.into_any_element()
        } else { panel.into_any_element() }
    }
    fn month_grid(
        &self,
        month: CalendarDate,
        orientation: CalendarOrientation,
        dates: &[Option<CalendarDate>],
        rules: &Rules,
        p: &CalendarAppearance,
        runtime: &Entity<Runtime>,
        measurements: &Rc<RefCell<Measurements>>,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::Stateful<gpui::Div> {
        let days = dates.len();
        let mut grid = div()
            .id("calendar-grid")
            .role(Role::Grid)
            .aria_label(month.format("%B %Y").to_string())
            .aria_column_count(if self.week_numbers { 8 } else { 7 })
            .aria_row_count(days as usize / 7 + 1)
            .flex()
            .flex_col();
        let weekdays = self.weekday_row(p);
        let weekdays = if orientation == CalendarOrientation::Vertical {
            weekdays.h(px(0.)).overflow_hidden()
        } else {
            weekdays
        };
        grid = grid.child(weekdays);
        if self.fill { grid = grid.w_full().min_w(px(0.)); }
        for (week_index, week) in dates.chunks(7).enumerate() {
            let mut day_cells = Vec::new();
            let mut row = div().id(("week", week_index)).role(Role::Row).flex();
            row.style().refine(&p.week);
            if self.fill { row = row.w_full().min_w(px(0.)).items_start(); }
            if self.week_numbers {
                let monday = week.iter().flatten().next().copied();
                let number = monday.map(|date| date.iso_week().week().to_string()).unwrap_or_default();
                let mut label = div().id(("week-number", week_index)).role(Role::RowHeader).aria_label(format!("Week {number}")).w(p.cell_size * 0.75).h(p.cell_size).flex().items_center().justify_center();
                label = if self.fill {
                    label.relative().child(div().absolute().inset_0().flex().items_center().justify_center().child(number))
                } else { label.child(number) };
                label.style().refine(&p.weekday);
                label.style().refine(&p.week_number);
                row = row.child(if self.fill { label.h_auto().max_h(p.cell_size).self_stretch().flex_shrink_0() } else { label.h(p.cell_size) });
            }
            for (day_index, date) in week.iter().enumerate() {
                let Some(date) = *date else {
                    day_cells.push(self.day_cell(p).into_any_element());
                    continue;
                };
                if !rules.visible_date(date) {
                    day_cells.push(self.day_cell(p).into_any_element());
                    continue;
                }
                let selected_state = day_state(self.value, date, month, self.today, !rules.enabled(date));
                let display_value = rules.display_value(runtime.read(cx).preview);
                let state = day_state(display_value, date, month, self.today, !rules.enabled(date));
                let show_outside = self.show_outside && !(self.booking.is_some() && self.count.get() > 1);
                if state.outside && !show_outside {
                    day_cells.push(self.day_cell(p).into_any_element());
                    continue;
                }
                let key = CellKey { month, date };
                let focus = runtime.read(cx).handles[&key].clone();
                let tab_stop =
                    runtime.read(cx).focused == Some(date) && key == rules.cell_key(date);
                let request = Rules::clone(rules);
                let rt = runtime.clone();
                let detail = self.day_detail.as_ref().and_then(|detail| detail(date, state, window, cx));
                let mut detail_id = None;
                let detail = detail.map(|detail| {
                    let id: SharedString = format!("calendar-{:?}-{month}-{date}-detail", runtime.entity_id()).into();
                    detail_id = Some(id.clone());
                    let description = detail.description;
                    let content = div().id("day-detail").role(Role::Label)
                        .accessibility_id(id).aria_label(description.clone())
                        .child(crate::popup::InertContent { child: detail.content }).into_any_element();
                    CalendarDayDetail { description, content }
                });
                let facts = CalendarDayContentFacts { date, state, detail };
                let content = match &self.day_content {
                    Some(content) => content(facts, window, cx),
                    None => {
                        let mut content = div().size_full().flex().flex_col().items_center().justify_center().child(date.day().to_string());
                        if let Some(detail) = facts.detail { content = content.child(detail.into_content()); }
                        content.into_any_element()
                    }
                };
                let booked = rules.booking.as_ref().is_some_and(|booking| (booking.booked)(date));
                let label = date.format("%A, %B %-d, %Y").to_string();
                let label = if booked { format!("{label}, booked") } else { label };
                let mut button = Button::new(("day", date.num_days_from_ce() as usize))
                    .track_focus(&focus)
                    .tab_stop(tab_stop)
                    .accessibility_label(label)
                    .disabled(state.disabled)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(p.cell_size)
                    .child(content)
                    .hover(|_| (p.day_hover)(state))
                    .active(|_| p.active.clone())
                    .focus_visible(|_| if self.presentation.as_ref().is_some_and(|presentation| presentation.focus == CalendarFocusPresentation::Layer) { StyleRefinement::default() } else { p.day_focus.clone() })
                    .on_click(move |event, window, cx| {
                        rt.update(cx, |runtime, cx| {
                            runtime.focused = Some(date);
                            runtime.pending = None;
                            runtime.handles[&request.cell_key(date)].focus(window, cx);
                            cx.notify();
                        });
                        request.select(
                            date,
                            if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                CalendarChangeReason::Keyboard
                            } else {
                                CalendarChangeReason::Pointer
                            },
                            &rt,
                            window,
                            cx,
                        );
                    });
                button.style().refine(&(p.day)(state));
                if booked { button = button.line_through(); }
                if let Some(transition) = &p.transition {
                    button = button.transition(transition.clone());
                }
                let mut element = button
                    .render_with_role(Role::GridCell, window, cx)
                    .aria_selected(selected_state.selected)
                    .aria_row_index(week_index + 2)
                    .aria_column_index(day_index + if self.week_numbers { 2 } else { 1 });
                if self.presentation.is_some() {
                    let measure = measurements.clone();
                    element = element.on_prepainted(move |bounds, window, _| {
                        measure.borrow_mut().buttons.insert(key, window.element_to_window(bounds));
                    });
                }
                let observe_hover = self.presentation.is_some();
                let preview_range = rules.booking.is_some() && matches!(self.value, CalendarValue::Range(Some(range)) if range.end.is_none());
                if observe_hover || preview_range {
                    let rt = runtime.clone();
                    element = element.on_hover(move |entered, _, cx| {
                        rt.update(cx, |runtime, cx| {
                            let next = hover_target(runtime.hovered, if *entered && !state.disabled { DayHover::Enter(date) } else { DayHover::Leave(date) });
                            let preview = if preview_range { hover_target(runtime.preview, if *entered && !state.disabled { DayHover::Enter(date) } else { DayHover::Leave(date) }) } else { runtime.preview };
                            if runtime.hovered != next || runtime.preview != preview {
                                runtime.hovered = next;
                                runtime.preview = preview;
                                cx.notify();
                            }
                        });
                    });
                }
                if let Some(id) = detail_id { element = element.aria_described_by(id); }
                if state.today {
                    element = element.aria_current(gpui::accesskit::AriaCurrent::Date);
                }
                if focus.is_focused(window) && !state.disabled {
                    let rt = runtime.clone();
                    let request = Rules::clone(rules);
                    let handle = focus.clone();
                    element = element.key_context("KinuCalendarDay").on_action(
                        move |action: &CalendarKey, window, cx| {
                            if !handle.is_focused(window) {
                                cx.propagate();
                                return;
                            }
                            window.prevent_default();
                            navigate(&rt, &request, date, action.command, window, cx);
                        },
                    );
                }
                if self.fill { element = element.size_full().max_w(p.cell_size).max_h(p.cell_size); }
                let mut cell = self.day_cell(p);
                if let Some(underlay) = &self.day_underlay {
                    cell = cell.child(div().absolute().inset_0().child(crate::popup::InertContent { child: underlay(date, state, window, cx) }));
                }
                cell = cell.child(element);
                cell.style().refine(&(p.day_container)(state));
                let cell = if focus.is_focused(window) && !self.presentation.as_ref().is_some_and(|presentation| presentation.focus == CalendarFocusPresentation::Layer) { gpui::deferred(cell).with_priority(1).into_any_element() } else { cell.into_any_element() };
                if self.presentation.is_some() {
                    let measure = measurements.clone();
                    day_cells.push(crate::popup::ObserveBounds::new(cell, move |bounds, window, _| {
                        measure.borrow_mut().days.insert(key, CalendarDayVisual { button_bounds: None, date, month, row: week_index, column: day_index, state: selected_state, bounds: window.element_to_window(bounds) });
                    }).into_any_element());
                } else { day_cells.push(cell); }
            }
            if self.fill {
                let cells = div().absolute().inset_0().flex().items_start().children(day_cells);
                let aspect_sizer = div().w_full().aspect_ratio(7.);
                let square_row = div().relative().w_full().max_h(p.cell_size).child(aspect_sizer).child(cells);
                row = row.child(div().flex_1().min_w(px(0.)).flex().flex_col().child(square_row));
            } else {
                row = row.children(day_cells);
            }
            grid = grid.child(row);
        }
        grid
    }

}
fn month_dates(month: CalendarDate, first: CalendarWeekday) -> Vec<Option<CalendarDate>> {
    let last = shift_month(month, 1)
        .and_then(|next| next.pred_opt())
        .unwrap_or(CalendarDate::MAX);
    let leading = weekday_offset(month, first);
    let days = (leading + last.day()).div_ceil(7) * 7;
    (0..days)
        .map(|offset| month.checked_add_signed(Duration::days(offset as i64 - leading as i64)))
        .collect()
}
impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        assert!(
            self.min <= self.max,
            "Calendar: min date {} exceeds max {}",
            self.min,
            self.max
        );
        assert!(
            self.appearance.cell_size > px(0.),
            "Calendar: positive cell size required"
        );
        let count = i32::try_from(self.count.get()).expect("Calendar month count must fit i32");
        assert!(
            shift_month(self.month, count - 1).is_some(),
            "Calendar displayed months must be representable"
        );
        install_keys(cx);
        let (nav_min, nav_max) = match self.caption_layout {
            CalendarCaptionLayout::Label => (CalendarDate::MIN, CalendarDate::MAX),
            CalendarCaptionLayout::Dropdown {
                start_year,
                end_year,
            } => (
                CalendarDate::from_ymd_opt(start_year, 1, 1).expect("Validated start year"),
                CalendarDate::from_ymd_opt(end_year, 12, 1).expect("Validated end year"),
            ),
        };
        let rules = Rules {
            count: self.count,
            value: self.value,
            month: self.month,
            first: self.first,
            min: self.min,
            max: self.max,
            disabled: self.disabled,
            required: self.required,
            nav_min,
            nav_max,
            disabled_date: self.disabled_date.clone(),
            booking: self.booking.clone(),
            change: self.change.clone(),
            month_change: self.month_change.clone(),
        };
        let panels: Vec<_> = (0..count)
            .map(|index| {
                let month = shift_month(self.month, index).expect("Validated month interval");
                (month, month_dates(month, self.first))
            })
            .collect();
        let keys: Vec<_> = panels
            .iter()
            .flat_map(|(month, dates)| {
                dates.iter().flatten().map(|date| CellKey {
                    month: *month,
                    date: *date,
                })
            })
            .collect();
        let initial = self
            .value
            .start()
            .filter(|date| rules.contains_month(*date) && rules.enabled(*date))
            .or_else(|| {
                (rules.contains_month(self.today) && rules.enabled(self.today))
                    .then_some(self.today)
            })
            .or_else(|| {
                keys.iter()
                    .map(|key| key.date)
                    .find(|date| rules.contains_month(*date) && rules.enabled(*date))
            });
        let runtime =
            window.use_keyed_state((self.id.clone(), "calendar-state"), cx, |_, cx| Runtime {
                viewport: CalendarViewport { month: self.month, count: self.count },
                retained: None,
                completion: None,
                month_open: BTreeMap::new(),
                year_open: BTreeMap::new(),
                focused: initial,
                pending: None,
                handles: BTreeMap::new(),
                preview: None,
                hovered: None,
                hovered_navigation: None,
                pressed: false,
                navigation_focus: [cx.focus_handle(), cx.focus_handle()],
                before_pick: None,
            });
        let now = cx.background_executor().now();
        let lifetime = if cx.reduce_motion() { None } else { self.presentation.as_ref().and_then(|presentation| presentation.months.as_ref()).map(|motion| motion.lifetime) };
        let current_viewport = CalendarViewport { month: self.month, count: self.count };
        runtime.update(cx, |runtime, _| {
            match lifetime {
                Some(CalendarMonthLifetime::Observed) => {
                    if runtime.viewport.count != current_viewport.count {
                        runtime.retained = None;
                        runtime.completion = None;
                    } else if runtime.viewport.month != current_viewport.month {
                        runtime.retained = Some(RetainedMonth { month: runtime.viewport.month, expires: now });
                        runtime.completion = Some(CalendarMonthCompletion::default());
                    } else if runtime.completion.as_ref().is_none_or(CalendarMonthCompletion::is_complete) {
                        runtime.retained = None;
                        runtime.completion = None;
                    }
                }
                timed => {
                    let retention = timed.and_then(|lifetime| match lifetime { CalendarMonthLifetime::Timed(duration) => Some(duration), CalendarMonthLifetime::Observed => None });
                    runtime.retained = retained_month(runtime.viewport, current_viewport, runtime.retained, retention, now);
                    runtime.completion = None;
                }
            }
            runtime.viewport = current_viewport;
        });
        let mut retained_keys = Vec::new();
        if let Some(retained) = runtime.read(cx).retained {
            window.request_animation_frame();
            for index in 0..self.count.get() {
                let month = shift_month(retained.month, index as i32).expect("Retained viewport was validated");
                retained_keys.extend(month_dates(month, self.first).into_iter().flatten().map(|date| CellKey { month, date }));
            }
        }
        runtime.update(cx, |runtime, cx| {
            runtime.handles.retain(|key, _| keys.contains(key) || retained_keys.contains(key));
            runtime
                .month_open
                .retain(|month, _| panels.iter().any(|panel| panel.0 == *month));
            runtime
                .year_open
                .retain(|month, _| panels.iter().any(|panel| panel.0 == *month));
            for key in keys.iter().chain(retained_keys.iter()) {
                runtime
                    .handles
                    .entry(*key)
                    .or_insert_with(|| cx.focus_handle());
            }
            if let Some(target) = runtime
                .pending
                .filter(|target| rules.contains_month(*target) && rules.enabled(*target))
            {
                runtime.focused = Some(target);
                runtime.pending = None;
                runtime.handles[&rules.cell_key(target)].focus(window, cx);
            }
            if runtime.focused.is_none_or(|date| {
                !runtime.handles.contains_key(&rules.cell_key(date)) || !rules.enabled(date)
            }) {
                runtime.focused = initial;
            }
        });
        let measurements = Rc::new(RefCell::new(Measurements::default()));
        let visual_runtime = runtime.clone();
        let visual_id = self.id.clone();
        let visual_rules = rules.clone();
        let p = &self.appearance;
        let width = p.cell_size * (7. + if self.week_numbers { 0.75 } else { 0. });
        let mut resolved = gpui::Style::default();
        resolved.refine(&p.months);
        let gap = resolved.gap.width.to_pixels(width.into(), window.rem_size());
        let horizontal_width = width * self.count.get() as f32 + gap * (self.count.get() - 1) as f32;
        let content = match self.orientation {
            CalendarOrientation::Auto if self.count.get() > 1 => {
                let narrow = self.months_panel(CalendarOrientation::Vertical, &panels, &rules, p, &runtime, &measurements, window, cx);
                let wide = self.months_panel(CalendarOrientation::Horizontal, &panels, &rules, p, &runtime, &measurements, window, cx);
                gpui::intrinsic_container_query(horizontal_width, narrow, wide).into_any_element()
            }
            CalendarOrientation::Vertical if self.count.get() > 1 => self.months_panel(CalendarOrientation::Vertical, &panels, &rules, p, &runtime, &measurements, window, cx),
            _ => self.months_panel(CalendarOrientation::Horizontal, &panels, &rules, p, &runtime, &measurements, window, cx),
        };
        let mut root = div().id(self.id.clone()).flex().flex_col().child(content);
        if self.fill {
            root = root.w_full().min_w(px(0.));
        } else if self.orientation == CalendarOrientation::Auto && self.count.get() > 1 {
            let mut root_style = gpui::Style::default();
            root_style.refine(&p.root);
            root_style.refine(&self.style);
            let padding = root_style.padding.left.to_pixels(horizontal_width.into(), window.rem_size())
                + root_style.padding.right.to_pixels(horizontal_width.into(), window.rem_size());
            root = root.w(horizontal_width + padding).min_w(px(0.)).max_w_full();
        }
        if rules.booking.is_some() && matches!(self.value, CalendarValue::Range(Some(range)) if range.end.is_none()) {
            let range_cancel = self.range_cancel.clone();
            root = root.key_context("KinuCalendarPendingRange").on_action(move |_: &CancelRange, window, cx| {
                let previous = runtime.read(cx).before_pick;
                if let Some(previous) = previous.filter(|_| range_cancel.is_some() || rules.change.is_some()) {
                    window.prevent_default();
                    cx.stop_propagation();
                    if let Some(cancel) = &range_cancel {
                        let CalendarValue::Range(previous) = previous else { unreachable!("pending range has a single-date initial value") };
                        cancel(previous, window, cx);
                    } else if let Some(change) = &rules.change {
                        change(previous, CalendarChangeReason::Keyboard, window, cx);
                    }
                    runtime.update(cx, |runtime, cx| {
                        runtime.preview = None;
                        cx.notify();
                    });
                }
            });
        }
        root.style().refine(&p.root);
        root.style().refine(&self.style);
        if let Some(presentation) = self.presentation {
            let down = visual_runtime.clone();
            let up = visual_runtime.clone();
            let outside = visual_runtime.clone();
            root = root.on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                down.update(cx, |runtime, cx| { if !runtime.pressed { runtime.pressed = true; cx.notify(); } });
            }).on_mouse_up(gpui::MouseButton::Left, move |_, _, cx| {
                up.update(cx, |runtime, cx| { if runtime.pressed { runtime.pressed = false; cx.notify(); } });
            }).on_mouse_up_out(gpui::MouseButton::Left, move |_, _, cx| {
                outside.update(cx, |runtime, cx| { if runtime.pressed { runtime.pressed = false; cx.notify(); } });
            });
            crate::popup::PresentationLayers {
                clip: crate::popup::PresentationLayerClip::Inherited,
                child: root.into_any_element(),
                behind: Some(presentation.behind),
                above: Some(presentation.above),
                snapshot: Rc::new(move |bounds, window, cx| {
                    let measured = measurements.borrow();
                    let state = visual_runtime.read(cx);
                    let hovered = if window.last_input_was_keyboard() { state.handles.iter().find(|(_, handle)| handle.is_focused(window)).map(|(key, _)| key.date) } else { state.hovered };
                    let hovered_navigation = if window.last_input_was_keyboard() { state.navigation_focus.iter().position(|handle| handle.is_focused(window)).map(|index| if index == 0 { CalendarNavigation::Previous } else { CalendarNavigation::Next }) } else { state.hovered_navigation };
                    let days = measured.days.iter().map(|(key, day)| {
                        let mut day = day.clone();
                        day.button_bounds = measured.buttons.get(key).copied();
                        day
                    }).collect::<Vec<_>>();
                    let focus_visible = if window.last_input_was_keyboard() { state.handles.iter().find(|(_, handle)| handle.is_focused(window)).and_then(|(key, _)| days.iter().find(|day| day.date == key.date)).cloned() } else { None };
                    let strip = measured.strip.map(|mut strip| { strip.weekday_bounds = measured.weekday_bounds; strip });
                    CalendarVisualFacts { focus_visible, strip, id: visual_id.clone(), bounds, days, navigation: measured.navigation.values().cloned().collect(), hovered, hovered_navigation, pressed: state.pressed, value: visual_rules.value, display_value: visual_rules.display_value(state.preview) }
                }),
            }.into_any_element()
        } else { root.into_any_element() }
    }
}
impl CalendarValue {
    pub fn start(self) -> Option<CalendarDate> {
        match self {
            Self::Single(date) => date,
            Self::Range(range) => range.map(CalendarRange::start),
        }
    }
}
#[cfg(test)]
pub(crate) mod tests;
