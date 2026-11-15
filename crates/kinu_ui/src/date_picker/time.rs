use std::fmt;

/// A wall-clock time with minute precision, independent of a date or time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDay(u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidTime {
    OutsideDay,
    EndBeforeStart,
}
impl fmt::Display for InvalidTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutsideDay => "time must be within 00:00 and 23:59",
            Self::EndBeforeStart => "time range end must not precede its start",
        })
    }
}
impl std::error::Error for InvalidTime {}

impl TimeOfDay {
    pub fn from_minutes(minutes: u16) -> Result<Self, InvalidTime> {
        (minutes < 1440)
            .then_some(Self(minutes))
            .ok_or(InvalidTime::OutsideDay)
    }
    pub fn new(hour: u8, minute: u8) -> Result<Self, InvalidTime> {
        if hour > 23 || minute > 59 {
            return Err(InvalidTime::OutsideDay);
        }
        Ok(Self(u16::from(hour) * 60 + u16::from(minute)))
    }
    pub fn minutes(self) -> u16 {
        self.0
    }
    pub fn hour(self) -> u8 {
        (self.0 / 60) as u8
    }
    pub fn minute(self) -> u8 {
        (self.0 % 60) as u8
    }
    /// Parses compact, colon, dot, or h-separated times, optionally followed by AM/PM.
    pub fn parse(input: &str) -> Option<Self> {
        let compact: String = input
            .chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect();
        let (digits, meridiem) = if let Some(rest) = compact.strip_suffix("am") {
            (rest, Some(false))
        } else if let Some(rest) = compact.strip_suffix("pm") {
            (rest, Some(true))
        } else if let Some(rest) = compact.strip_suffix('a') {
            (rest, Some(false))
        } else if let Some(rest) = compact.strip_suffix('p') {
            (rest, Some(true))
        } else {
            (compact.as_str(), None)
        };
        let (hour, minute) = if let Some(index) = digits.find([':', '.', 'h']) {
            let (hour, tail) = digits.split_at(index);
            let minute = &tail[1..];
            if !(1..=2).contains(&hour.len())
                || !hour.bytes().all(|b| b.is_ascii_digit())
                || !(minute.is_empty()
                    || minute.len() == 2 && minute.bytes().all(|b| b.is_ascii_digit()))
            {
                return None;
            }
            (
                hour.parse::<u8>().ok()?,
                if minute.is_empty() {
                    0
                } else {
                    minute.parse::<u8>().ok()?
                },
            )
        } else {
            if digits.is_empty() || digits.len() > 4 || !digits.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            if digits.len() <= 2 {
                (digits.parse::<u8>().ok()?, 0)
            } else {
                let split = digits.len() - 2;
                (
                    digits[..split].parse::<u8>().ok()?,
                    digits[split..].parse::<u8>().ok()?,
                )
            }
        };
        let hour = match meridiem {
            Some(pm) if (1..=12).contains(&hour) => hour % 12 + if pm { 12 } else { 0 },
            Some(_) => return None,
            None => hour,
        };
        Self::new(hour, minute).ok()
    }
    pub fn format(self, cycle: HourCycle) -> String {
        match cycle {
            HourCycle::H24 => format!("{:02}:{:02}", self.hour(), self.minute()),
            HourCycle::H12 => format!(
                "{}:{:02} {}",
                match self.hour() % 12 {
                    0 => 12,
                    h => h,
                },
                self.minute(),
                if self.hour() < 12 { "AM" } else { "PM" }
            ),
        }
    }
}
impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour(), self.minute())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HourCycle {
    H12,
    H24,
}

/// A same-day range. Its end cannot precede its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeRange {
    pub(super) start: TimeOfDay,
    pub(super) end: TimeOfDay,
}
impl TimeRange {
    pub fn start(self) -> TimeOfDay {
        self.start
    }
    pub fn end(self) -> TimeOfDay {
        self.end
    }
    pub fn new(start: TimeOfDay, end: TimeOfDay) -> Result<Self, InvalidTime> {
        if end < start {
            return Err(InvalidTime::EndBeforeStart);
        }
        Ok(Self { start, end })
    }
    /// Preserves the nonnegative duration and clips the end at the last minute of the day.
    pub fn shifted_end(self, next_start: TimeOfDay) -> TimeOfDay {
        TimeOfDay((next_start.0 + self.end.0.saturating_sub(self.start.0)).min(1439))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSlot {
    pub time: TimeOfDay,
    pub duration_minutes: Option<u16>,
}

/// Generates same-day candidates. End-time candidates are strictly after `after`.
pub fn time_slots(step_minutes: u16, after: Option<TimeOfDay>) -> Vec<TimeSlot> {
    let step = u32::from(step_minutes.max(1));
    let start = after.map_or(0, |time| u32::from(time.0) + step);
    let mut slots: Vec<_> = (start..1440)
        .step_by(step as usize)
        .map(|minutes| TimeSlot {
            time: TimeOfDay(minutes as u16),
            duration_minutes: after.map(|time| minutes as u16 - time.0),
        })
        .collect();
    if slots.is_empty()
        && let Some(after) = after
        && after.0 < 1439
    {
        slots.push(TimeSlot {
            time: TimeOfDay(1439),
            duration_minutes: Some(1439 - after.0),
        });
    }
    slots
}

/// Returns the closest candidate, retaining the earlier candidate for an equal distance.
pub fn nearest_time_slot(slots: &[TimeSlot], time: TimeOfDay) -> Option<usize> {
    slots
        .iter()
        .enumerate()
        .min_by_key(|(_, slot)| slot.time.0.abs_diff(time.0))
        .map(|(index, _)| index)
}

pub fn format_time_duration(minutes: u16) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes}min"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}min"),
    }
}

use crate::combobox::ComboboxCustomValues;
use crate::{Combobox, ComboboxItem, ComboboxItemState};
use gpui::{
    AnyElement, App, Context, ElementId, IntoElement, ParentElement, RenderOnce, SharedString,
    StyleRefinement, Styled, Window,
};
use std::rc::Rc;

type TimeSlotPresentation = Rc<dyn Fn(TimeSlot, ComboboxItemState) -> gpui::Div>;
type TimeFrame = Box<dyn FnOnce(Combobox<TimeOfDay>, &mut Window, &mut App) -> AnyElement>;
type TimeCommit = Rc<dyn Fn(TimeOfDay, &mut Window, &mut App)>;
type TimePresentation =
    Box<dyn FnOnce(Combobox<TimeOfDay>, &mut Window, &mut App) -> Combobox<TimeOfDay>>;

/// Time candidates and formatting. The reference only determines the initially highlighted row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeFieldOptions {
    pub hour_cycle: HourCycle,
    pub step_minutes: u16,
    pub after: Option<TimeOfDay>,
    pub initial_reference: TimeOfDay,
}
struct TimeFieldRuntime {
    committed: Option<TimeOfDay>,
    query: SharedString,
    open: bool,
}
/// A controlled minute-precision field with native editable-combobox navigation and IME.
/// Invalid drafts and Escape restore the caller's value without emitting a commit.
#[derive(IntoElement)]
pub struct TimeField {
    id: ElementId,
    value: Option<TimeOfDay>,
    options: TimeFieldOptions,
    disabled: bool,
    read_only: bool,
    label: SharedString,
    placeholder: SharedString,
    commit: Option<TimeCommit>,
    presentation: Option<TimePresentation>,
    frame: Option<TimeFrame>,
    slot_presentation: Option<TimeSlotPresentation>,
    content_suffix: Option<AnyElement>,
    style: StyleRefinement,
}
impl TimeField {
    pub fn new(
        id: impl Into<ElementId>,
        value: Option<TimeOfDay>,
        options: TimeFieldOptions,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            options,
            disabled: false,
            read_only: false,
            label: "Time".into(),
            placeholder: "".into(),
            commit: None,
            presentation: None,
            frame: None,
            slot_presentation: None,
            content_suffix: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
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
    pub fn on_commit(
        mut self,
        commit: impl Fn(TimeOfDay, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.commit = Some(Rc::new(commit));
        self
    }
    /// Reserves inert trailing content, hiding its paint while the time is being edited.
    pub fn content_suffix(mut self, suffix: AnyElement) -> Self {
        self.content_suffix = Some(suffix);
        self
    }
    /// Decorates generated candidates from native time and selection facts.
    pub fn slot_presentation(
        mut self,
        render: impl Fn(TimeSlot, ComboboxItemState) -> gpui::Div + 'static,
    ) -> Self {
        self.slot_presentation = Some(Rc::new(render));
        self
    }
    /// Places inert content around the already wired editable combobox.
    pub fn frame(
        mut self,
        frame: impl FnOnce(Combobox<TimeOfDay>, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.frame = Some(Box::new(frame));
        self
    }
    /// Decorates the existing native control and list without replacing their input rules.
    pub fn presentation(
        mut self,
        presentation: impl FnOnce(Combobox<TimeOfDay>, &mut Window, &mut App) -> Combobox<TimeOfDay>
        + 'static,
    ) -> Self {
        self.presentation = Some(Box::new(presentation));
        self
    }
}
impl Styled for TimeField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for TimeField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let cycle = self.options.hour_cycle;
        let value = self.value;
        let state = window.use_keyed_state((self.id.clone(), "time-field"), cx, |_, _| {
            TimeFieldRuntime {
                committed: value,
                query: value
                    .map(|value| value.format(cycle))
                    .unwrap_or_default()
                    .into(),
                open: false,
            }
        });
        state.update(cx, |state, _| {
            if state.committed != value {
                state.query = value
                    .map(|value| value.format(cycle))
                    .unwrap_or_default()
                    .into();
                state.committed = value;
            }
        });
        let after = self.options.after;
        let policy = ComboboxCustomValues::new(
            move |query| {
                TimeOfDay::parse(query).filter(|time| after.is_none_or(|after| *time > after))
            },
            move |value: &TimeOfDay| value.format(cycle).into(),
            |left: &TimeOfDay, right: &TimeOfDay| {
                u64::from(left.minutes().abs_diff(right.minutes()))
            },
            self.options.initial_reference,
        );
        let (query, open) = {
            let state = state.read(cx);
            (state.query.clone(), state.open)
        };
        let editing =
            open || query.as_ref() != value.map(|value| value.format(cycle)).unwrap_or_default();
        let query_owner = state.downgrade();
        let open_owner = state.downgrade();
        let commit = self.commit;
        let slot_presentation = self.slot_presentation;
        let mut control = Combobox::new(self.id.clone(), value, query, open)
            .custom_values(policy)
            .show_trigger(false)
            .accessibility_label(self.label)
            .placeholder(self.placeholder)
            .disabled(self.disabled)
            .read_only(self.read_only)
            .items(
                time_slots(self.options.step_minutes, after)
                    .into_iter()
                    .map(|slot| {
                        let item = ComboboxItem::new(
                            gpui::ElementId::NamedChild(
                                std::sync::Arc::new(self.id.clone()),
                                format!("time-slot-{}", slot.time.minutes()).into(),
                            ),
                            slot.time,
                            slot.time.format(cycle),
                        );
                        match &slot_presentation {
                            Some(render) => {
                                let render = render.clone();
                                item.content_with_state(move |state| render(slot, state))
                            }
                            None => item,
                        }
                    }),
            )
            .on_query_change(move |query, _, _, cx| {
                if let Some(owner) = query_owner.upgrade() {
                    owner.update(cx, |state, cx: &mut Context<TimeFieldRuntime>| {
                        state.query = query.clone();
                        cx.notify();
                    });
                }
            })
            .on_open_change(move |open, _, _, cx| {
                if let Some(owner) = open_owner.upgrade() {
                    owner.update(cx, |state, cx: &mut Context<TimeFieldRuntime>| {
                        state.open = open;
                        cx.notify();
                    });
                }
            })
            .on_value_change(move |value, _, window, cx| {
                if let Some(value) = value
                    && let Some(commit) = &commit
                {
                    commit(*value, window, cx);
                }
            });
        if let Some(suffix) = self.content_suffix {
            control = control.control_suffix(crate::popup::InertContent {
                child: gpui::div()
                    .flex_none()
                    .opacity(if editing { 0. } else { 1. })
                    .child(suffix)
                    .into_any_element(),
            });
        }
        *control.style() = self.style;
        if let Some(presentation) = self.presentation {
            control = presentation(control, window, cx);
        }
        if let Some(frame) = self.frame {
            frame(control, window, cx)
        } else {
            control.into_any_element()
        }
    }
}

#[cfg(test)]
#[path = "time_tests.rs"]
mod tests;
