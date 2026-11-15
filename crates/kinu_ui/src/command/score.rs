use std::collections::HashMap;

/// Fuzzy relevance using the command-score matching weights and word boundaries.
pub(super) fn score(label: &str, query: &str, keywords: &[gpui::SharedString]) -> f64 {
    let text = if keywords.is_empty() {
        label.to_owned()
    } else {
        format!(
            "{} {}",
            label,
            keywords
                .iter()
                .map(|s| s.as_ref())
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    let original: Vec<u16> = text.encode_utf16().collect();
    let query_original: Vec<u16> = query.encode_utf16().collect();
    let lower: Vec<u16> = format_input(&text).encode_utf16().collect();
    let needle: Vec<u16> = format_input(query).encode_utf16().collect();
    Matcher {
        original: &original,
        query_original: &query_original,
        lower: &lower,
        needle: &needle,
        memo: HashMap::new(),
    }
    .at(0, 0)
}
fn space(c: u16) -> bool {
    matches!(c, 0x0009..=0x000d | 0x0020 | 0x00a0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff | 0x002d)
}
fn gap(c: u16) -> bool {
    b"\\/_+.#\"@[({&".iter().any(|&g| g as u16 == c)
}
fn format_input(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| {
            if u16::try_from(c as u32).is_ok_and(space) {
                ' '
            } else {
                c
            }
        })
        .collect()
}
struct Matcher<'a> {
    original: &'a [u16],
    query_original: &'a [u16],
    lower: &'a [u16],
    needle: &'a [u16],
    memo: HashMap<(usize, usize), f64>,
}
impl Matcher<'_> {
    fn at(&mut self, start: usize, q: usize) -> f64 {
        if q == self.query_original.len() {
            return if start == self.original.len() {
                1.
            } else {
                0.99
            };
        }
        if q > self.query_original.len() {
            return 0.;
        }
        if let Some(&v) = self.memo.get(&(start, q)) {
            return v;
        }
        let mut best = 0.;
        let Some(&target) = self.needle.get(q) else {
            return 0.;
        };
        for index in start..self.lower.len() {
            if self.lower[index] != target {
                continue;
            }
            let mut result = self.at(index + 1, q + 1);
            if result > best {
                if index == start {
                } else if index > 0 && self.original.get(index - 1).is_some_and(|&c| gap(c)) {
                    result *= 0.8;
                    if start > 0 {
                        result *= 0.999_f64.powi(
                            self.original[start..index - 1]
                                .iter()
                                .filter(|&&c| gap(c))
                                .count() as i32,
                        );
                    }
                } else if index > 0 && self.original.get(index - 1).is_some_and(|&c| space(c)) {
                    result *= 0.9;
                    if start > 0 {
                        result *= 0.999_f64.powi(
                            self.original[start..index - 1]
                                .iter()
                                .filter(|&&c| space(c))
                                .count() as i32,
                        );
                    }
                } else {
                    result *= 0.17;
                    if start > 0 {
                        result *= 0.999_f64.powi((index - start) as i32);
                    }
                }
                if self.original.get(index) != self.query_original.get(q) {
                    result *= 0.9999;
                }
            }
            let previous = index.checked_sub(1).and_then(|i| self.lower.get(i));
            let next = self.needle.get(q + 1);
            if (result < 0.1 && next.is_some() && previous == next)
                || (next == Some(&target) && previous != Some(&target))
            {
                result = result.max(self.at(index + 1, q + 2) * 0.1);
            }
            if result > best {
                best = result;
            }
        }
        self.memo.insert((start, q), best);
        best
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranking_prefers_exact_then_prefix_and_word_starts() {
        assert_eq!(score("Calendar", "Calendar", &[]), 1.);
        assert!(score("Calendar", "cal", &[]) > score("Create calendar", "cal", &[]));
        assert!(score("Open Settings", "os", &[]) > score("Offsets", "os", &[]));
        assert!(score("Preferences", "settings", &["settings".into()]) > 0.);
        assert_eq!(score("Calendar", "xyz", &[]), 0.);
        assert!(score("Calendar", "cla", &[]) > 0.);
    }
    #[test]
    fn matching_weights_and_utf16_boundaries_match_reference_scores() {
        for (label, query, keywords, expected) in [
            ("Calendar", "Calendar", vec![], 1.),
            ("Calendar", "cal", vec![], 0.989901),
            ("Create calendar", "cal", vec![], 0.891),
            ("Open Settings", "os", vec![], 0.8908218089100001),
            ("Offsets", "os", vec![], 0.16913478313101976),
            ("Preferences", "settings", vec!["settings".into()], 0.9),
            ("Calendar", "cla", vec![], 0.09899010000000001),
            ("A-B C", "abc", vec![], 0.80975702429919),
            ("A\u{85}B", "ab", vec![], 0.1697960356983),
            ("A\u{feff}B", "ab", vec![], 0.899820009),
            ("🙂 Plan", "🙂p", vec![], 0.8909109000000001),
            ("İstanbul", "i", vec![], 0.989901),
            ("straße", "str", vec![], 0.99),
        ] {
            let actual = score(label, query, &keywords);
            assert!(
                (actual - expected).abs() < 1e-12,
                "{label:?}, {query:?}: {actual} vs {expected}"
            );
        }
    }
}
