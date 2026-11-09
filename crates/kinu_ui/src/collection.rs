use std::time::Duration;

/// Text and availability in the current rendered collection order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CollectionItem<'a> {
    pub text: &'a str,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CollectionNavigation {
    Previous,
    Next,
    First,
    Last,
}

/// Returns a focus/highlight target, leaving application-owned selection intact.
/// Previous and next wrap and skip unavailable items. With no current target,
/// next starts at the first item and previous starts at the last item.
pub(crate) fn navigation_target(
    items: &[CollectionItem<'_>],
    current: Option<usize>,
    navigation: CollectionNavigation,
) -> Option<usize> {
    assert!(
        current.is_none_or(|index| index < items.len()),
        "collection navigation index must belong to the current items"
    );
    match navigation {
        CollectionNavigation::First => items.iter().position(|item| item.enabled),
        CollectionNavigation::Last => items.iter().rposition(|item| item.enabled),
        CollectionNavigation::Next | CollectionNavigation::Previous => {
            if items.is_empty() {
                return None;
            }
            let forward = navigation == CollectionNavigation::Next;
            let start = match (current, forward) {
                (Some(index), true) => (index + 1) % items.len(),
                (Some(0), false) | (None, false) => items.len() - 1,
                (Some(index), false) => index - 1,
                (None, true) => 0,
            };
            (0..items.len())
                .map(|distance| {
                    if forward {
                        (start + distance) % items.len()
                    } else {
                        (start + items.len() - distance) % items.len()
                    }
                })
                .find(|index| items[*index].enabled)
        }
    }
}

/// A typing session independent of focus, open state, and selected values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Typeahead {
    buffer: String,
    last_input: Option<Duration>,
    last_match: Option<usize>,
    session_start: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TypeaheadResult {
    pub state: Typeahead,
    pub matched: Option<usize>,
    pub typing: bool,
}

impl Typeahead {
    pub(crate) fn new() -> Self {
        Self {
            buffer: String::new(),
            last_input: None,
            last_match: None,
            session_start: None,
        }
    }

    /// Reads typing activity from a caller-supplied monotonic clock.
    pub(crate) fn is_typing(&self, now: Duration, timeout: Duration) -> bool {
        validate_clock(self.last_input, now, timeout);
        !self.buffer.is_empty() && self.last_input.is_some_and(|last| now - last < timeout)
    }

    /// Ends a session, for example when focus leaves the whole composite.
    pub(crate) fn reset(&self) -> Self {
        Self::new()
    }

    /// Matches a printable character and returns the next session state.
    ///
    /// Callers filter modified keystrokes and composition events and decide
    /// whether a match moves highlight or requests selection. A leading Space
    /// may instead activate the control; during a session Space is part of the
    /// label. Prefix matching ignores case, skips unavailable items, and wraps
    /// from the current selected item, or the active item when none is selected.
    /// Repeated first letters cycle unless an available label starts with a
    /// doubled letter, in which case that prefix must remain typeable.
    pub(crate) fn search(
        &self,
        items: &[CollectionItem<'_>],
        selected: Option<usize>,
        active: Option<usize>,
        input: char,
        now: Duration,
        timeout: Duration,
    ) -> TypeaheadResult {
        let mut bytes = [0; 4];
        self.search_text(
            items,
            selected,
            active,
            input.encode_utf8(&mut bytes),
            now,
            timeout,
        )
    }

    /// Adds one committed text transaction and matches its complete prefix once.
    pub(crate) fn search_text(
        &self,
        items: &[CollectionItem<'_>],
        selected: Option<usize>,
        active: Option<usize>,
        input: &str,
        now: Duration,
        timeout: Duration,
    ) -> TypeaheadResult {
        validate_clock(self.last_input, now, timeout);
        assert!(
            !input.is_empty() && !input.chars().any(char::is_control),
            "typeahead requires nonempty printable text"
        );
        assert!(
            selected.is_none_or(|index| index < items.len()),
            "typeahead selected index must belong to the current items"
        );
        assert!(
            active.is_none_or(|index| index < items.len()),
            "typeahead active index must belong to the current items"
        );
        let mut state = if self.is_typing(now, timeout) {
            self.clone()
        } else {
            self.reset()
        };
        if state.buffer.is_empty() {
            state.session_start = selected.or(active);
        }
        let rapid_cycle = items.iter().filter(|item| item.enabled).all(|item| {
            let lower = item.text.to_lowercase();
            let mut characters = lower.chars();
            let first = characters.next();
            first.is_none() || first != characters.next()
        });
        if rapid_cycle && input.chars().count() == 1 && state.buffer == input {
            state.buffer.clear();
            state.session_start = state.last_match;
        }
        state.buffer.push_str(input);
        state.last_input = Some(now);
        let start = if items.is_empty() {
            0
        } else {
            state
                .session_start
                .map_or(0, |index| (index + 1) % items.len())
        };
        let matched = match_prefix(items, &state.buffer, start);
        if let Some(index) = matched {
            state.last_match = Some(index);
        } else if input != " " {
            state.buffer.clear();
        }
        let typing = !state.buffer.is_empty();
        TypeaheadResult {
            state,
            matched,
            typing,
        }
    }
}

fn match_prefix(items: &[CollectionItem<'_>], prefix: &str, start: usize) -> Option<usize> {
    let prefix = prefix.to_lowercase();
    (0..items.len())
        .map(|offset| (start + offset) % items.len())
        .find(|index| {
            let item = items[*index];
            item.enabled && !item.text.is_empty() && item.text.to_lowercase().starts_with(&prefix)
        })
}

fn validate_clock(last_input: Option<Duration>, now: Duration, timeout: Duration) {
    assert!(!timeout.is_zero(), "typeahead timeout must be positive");
    assert!(
        last_input.is_none_or(|last| now >= last),
        "typeahead clock must be monotonic"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMEOUT: Duration = Duration::from_millis(750);

    fn items() -> [CollectionItem<'static>; 5] {
        [
            CollectionItem {
                text: "Gala",
                enabled: true,
            },
            CollectionItem {
                text: "Granny Smith",
                enabled: false,
            },
            CollectionItem {
                text: "Fuji",
                enabled: true,
            },
            CollectionItem {
                text: "Golden Delicious",
                enabled: true,
            },
            CollectionItem {
                text: "Gravenstein",
                enabled: true,
            },
        ]
    }

    #[test]
    fn navigation_wraps_skips_disabled_and_supports_endpoints() {
        let items = items();
        for (current, command, expected) in [
            (Some(0), CollectionNavigation::Next, Some(2)),
            (Some(4), CollectionNavigation::Next, Some(0)),
            (Some(2), CollectionNavigation::Previous, Some(0)),
            (Some(0), CollectionNavigation::Previous, Some(4)),
            (None, CollectionNavigation::Next, Some(0)),
            (None, CollectionNavigation::Previous, Some(4)),
            (Some(3), CollectionNavigation::First, Some(0)),
            (Some(0), CollectionNavigation::Last, Some(4)),
        ] {
            assert_eq!(navigation_target(&items, current, command), expected);
        }
    }

    #[test]
    fn empty_or_unavailable_collections_have_no_target() {
        for command in [
            CollectionNavigation::Next,
            CollectionNavigation::Previous,
            CollectionNavigation::First,
            CollectionNavigation::Last,
        ] {
            assert_eq!(navigation_target(&[], None, command), None);
            assert_eq!(
                navigation_target(
                    &[CollectionItem {
                        text: "Gala",
                        enabled: false
                    }],
                    Some(0),
                    command
                ),
                None
            );
        }
        let result = Typeahead::new().search(&[], None, None, 'g', Duration::ZERO, TIMEOUT);
        assert_eq!(result.matched, None);
        assert!(!result.typing);
    }

    #[test]
    fn only_available_item_can_be_its_own_neighbor() {
        let items = [
            CollectionItem {
                text: "Gala",
                enabled: false,
            },
            CollectionItem {
                text: "Fuji",
                enabled: true,
            },
        ];
        assert_eq!(
            navigation_target(&items, Some(1), CollectionNavigation::Next),
            Some(1)
        );
        assert_eq!(
            navigation_target(&items, Some(1), CollectionNavigation::Previous),
            Some(1)
        );
    }

    #[test]
    fn typing_cycles_matching_labels_without_selecting_them() {
        let original = Typeahead::new();
        let first = original.search(&items(), Some(0), Some(2), 'g', Duration::ZERO, TIMEOUT);
        assert_eq!(first.matched, Some(3));
        assert_eq!(original, Typeahead::new());
        let next = first.state.search(
            &items(),
            Some(0),
            Some(3),
            'g',
            Duration::from_millis(50),
            TIMEOUT,
        );
        assert_eq!(next.matched, Some(4));
        let wrapped = next.state.search(
            &items(),
            Some(0),
            Some(4),
            'g',
            Duration::from_millis(100),
            TIMEOUT,
        );
        assert_eq!(wrapped.matched, Some(0));
    }

    #[test]
    fn extended_prefix_stays_anchored_to_the_start_of_the_session() {
        let first = Typeahead::new().search(&items(), Some(0), None, 'g', Duration::ZERO, TIMEOUT);
        let second = first.state.search(
            &items(),
            Some(3),
            Some(3),
            'r',
            Duration::from_millis(10),
            TIMEOUT,
        );
        assert_eq!(second.matched, Some(4));
        let third = second.state.search(
            &items(),
            Some(4),
            Some(4),
            'a',
            Duration::from_millis(20),
            TIMEOUT,
        );
        assert_eq!(third.matched, Some(4));
    }

    #[test]
    fn timeout_starts_from_the_current_selection_at_the_exact_deadline() {
        let first = Typeahead::new().search(&items(), Some(0), None, 'g', Duration::ZERO, TIMEOUT);
        assert!(first.state.is_typing(Duration::from_millis(749), TIMEOUT));
        assert!(!first.state.is_typing(TIMEOUT, TIMEOUT));
        let next = first
            .state
            .search(&items(), Some(3), None, 'g', TIMEOUT, TIMEOUT);
        assert_eq!(next.matched, Some(4));
    }

    #[test]
    fn reset_and_unmatched_prefix_allow_a_fresh_session() {
        let first = Typeahead::new().search(&items(), Some(0), None, 'z', Duration::ZERO, TIMEOUT);
        assert_eq!(first.matched, None);
        assert!(!first.typing);
        let found = first.state.search(
            &items(),
            Some(0),
            None,
            'f',
            Duration::from_millis(20),
            TIMEOUT,
        );
        assert_eq!(found.matched, Some(2));
        let reset = found.state.reset();
        assert!(!reset.is_typing(Duration::from_millis(30), TIMEOUT));
        let fresh = reset.search(
            &items(),
            Some(3),
            None,
            'g',
            Duration::from_millis(30),
            TIMEOUT,
        );
        assert_eq!(fresh.matched, Some(4));
    }

    #[test]
    fn spaces_continue_labels_inside_a_session() {
        let entries = [
            CollectionItem {
                text: "New York",
                enabled: true,
            },
            CollectionItem {
                text: "New Orleans",
                enabled: true,
            },
        ];
        let mut session = Typeahead::new();
        let mut matched = None;
        for (index, input) in "new o".chars().enumerate() {
            let result = session.search(
                &entries,
                None,
                matched,
                input,
                Duration::from_millis(index as u64 * 10),
                TIMEOUT,
            );
            matched = result.matched;
            session = result.state;
        }
        assert_eq!(matched, Some(1));
    }

    #[test]
    fn doubled_leading_letters_are_typeable() {
        let entries = [
            CollectionItem {
                text: "Aaron",
                enabled: true,
            },
            CollectionItem {
                text: "Ada",
                enabled: true,
            },
        ];
        let first = Typeahead::new().search(&entries, None, None, 'a', Duration::ZERO, TIMEOUT);
        assert_eq!(first.matched, Some(0));
        let second = first.state.search(
            &entries,
            None,
            Some(0),
            'a',
            Duration::from_millis(10),
            TIMEOUT,
        );
        assert_eq!(second.matched, Some(0));
        assert_eq!(second.state.buffer, "aa");
    }

    #[test]
    fn disabled_doubled_labels_do_not_prevent_rapid_cycling() {
        let entries = [
            CollectionItem {
                text: "Aaron",
                enabled: false,
            },
            CollectionItem {
                text: "Ada",
                enabled: true,
            },
            CollectionItem {
                text: "Alan",
                enabled: true,
            },
        ];
        let first = Typeahead::new().search(&entries, None, None, 'a', Duration::ZERO, TIMEOUT);
        let next = first.state.search(
            &entries,
            None,
            Some(1),
            'a',
            Duration::from_millis(10),
            TIMEOUT,
        );
        assert_eq!(next.matched, Some(2));
    }

    #[test]
    fn unicode_prefix_matching_is_case_insensitive() {
        let entries = [
            CollectionItem {
                text: "Éclair",
                enabled: true,
            },
            CollectionItem {
                text: "東京",
                enabled: true,
            },
        ];
        assert_eq!(
            Typeahead::new()
                .search(&entries, None, None, 'é', Duration::ZERO, TIMEOUT)
                .matched,
            Some(0)
        );
        assert_eq!(
            Typeahead::new()
                .search(&entries, None, None, '東', Duration::ZERO, TIMEOUT)
                .matched,
            Some(1)
        );
    }

    #[test]
    fn changed_items_and_duplicate_labels_still_use_current_order() {
        let entries = [
            CollectionItem {
                text: "Gala",
                enabled: true,
            },
            CollectionItem {
                text: "Gala",
                enabled: true,
            },
        ];
        let first = Typeahead::new().search(&entries, Some(0), None, 'g', Duration::ZERO, TIMEOUT);
        assert_eq!(first.matched, Some(1));
        let shortened = first.state.search(
            &entries[..1],
            Some(0),
            None,
            'g',
            Duration::from_millis(10),
            TIMEOUT,
        );
        assert_eq!(shortened.matched, Some(0));
    }

    #[test]
    #[should_panic(expected = "typeahead clock must be monotonic")]
    fn clock_reversal_is_rejected() {
        let first = Typeahead::new().search(
            &items(),
            None,
            None,
            'g',
            Duration::from_millis(10),
            TIMEOUT,
        );
        first
            .state
            .search(&items(), None, None, 'g', Duration::from_millis(9), TIMEOUT);
    }

    #[test]
    #[should_panic(expected = "typeahead timeout must be positive")]
    fn zero_timeout_is_rejected() {
        Typeahead::new().search(&items(), None, None, 'g', Duration::ZERO, Duration::ZERO);
    }

    #[test]
    #[should_panic(expected = "collection navigation index must belong to the current items")]
    fn stale_navigation_index_is_rejected() {
        navigation_target(&items(), Some(5), CollectionNavigation::Next);
    }
}
