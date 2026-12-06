//! Suggestions for near misses: a section keyword or SSF keyword written with
//! one letter wrong or in the wrong case, or prose missing its `Rule:` marker.

use crate::errors::Hint;

/// A suggestion for a state line that matches no form.
pub fn for_line(text: &str, top_level: bool) -> Option<Hint> {
    if text == "Rule:" {
        return Some(Hint::EmptyRule);
    }
    let first = text.split_whitespace().next().unwrap_or("");
    if first != "Rule:" && ["rule:", "invariant:", "note:"].contains(&first.to_lowercase().as_str())
    {
        return Some(Hint::RuleMarker);
    }
    if !top_level && misplaced_modifiers(text) {
        return Some(Hint::ModifierOrder);
    }
    for word in text.split_whitespace() {
        if let Some(keyword) = near_keyword(word) {
            return Some(Hint::Keyword {
                written: word.to_string(),
                keyword,
            });
        }
    }
    if top_level && text.contains(" is ") && (text.contains(',') || text.contains(" or ")) {
        return Some(Hint::ClassificationOutsideSet);
    }
    None
}

fn misplaced_modifiers(text: &str) -> bool {
    let mut words = text.split(' ').filter(|word| !word.is_empty());
    if !matches!(words.next(), Some("a" | "an")) {
        return false;
    }
    if words.clone().next() == Some("optional") {
        words.next();
    }
    if words.clone().next() == Some("unique") {
        words.next();
    }
    matches!(words.next(), Some("optional" | "unique"))
}

/// The section keyword that `text` is probably meant to be.
pub fn near_section(text: &str, sections: &[&'static str]) -> Option<&'static str> {
    let lower = text.to_lowercase();
    sections
        .iter()
        .copied()
        .find(|keyword| lower == *keyword || one_edit_apart(&lower, keyword))
}

/// Keywords long enough that a near miss is worth pointing out.
const KEYWORDS: [&str; 5] = ["optional", "unique", "with", "set", "seq"];

fn near_keyword(word: &str) -> Option<&'static str> {
    if KEYWORDS.contains(&word) {
        return None;
    }
    let lower = word.to_lowercase();
    KEYWORDS.iter().copied().find(|keyword| {
        lower == *keyword || (word.chars().count() >= 4 && one_edit_apart(&lower, keyword))
    })
}

/// Whether two words differ by one letter changed, added, or removed, or by
/// two neighbouring letters swapped.
pub(crate) fn one_edit_apart(a: &str, b: &str) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a == b {
        return false;
    }
    let (short, long) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    if long.len() - short.len() > 1 {
        return false;
    }
    let same = short
        .iter()
        .zip(long.iter())
        .take_while(|(x, y)| x == y)
        .count();
    if short.len() < long.len() {
        return short[same..] == long[same + 1..];
    }
    let changed = short[same + 1..] == long[same + 1..];
    let swapped = same + 1 < short.len()
        && short[same] == long[same + 1]
        && short[same + 1] == long[same]
        && short[same + 2..] == long[same + 2..];
    changed || swapped
}
