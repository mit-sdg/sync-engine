//! One-word repairs for state lines and hints for lines that remain unrecognized.

use std::ops::Range;

use crate::errors::{Hint, Position};
use crate::grammar::KEYWORDS;

pub struct Repair<T> {
    pub reading: T,
    pub hint: Hint,
    pub edited_at: Position,
}

/// Use a repair only when every edit that parses has the same reading.
pub fn repair<T: Eq>(
    text: &str,
    at: &dyn Fn(usize) -> Position,
    parse: impl Fn(&str, &dyn Fn(usize) -> Position) -> Option<T>,
) -> Result<Repair<T>, Vec<T>> {
    for rank in [Rank::Spelling, Rank::Conjunction, Rank::Removal] {
        match repair_at_rank(text, at, &parse, rank) {
            Err(readings) if readings.is_empty() => {}
            result => return result,
        }
    }
    Err(Vec::new())
}

#[derive(Clone, Copy)]
enum Rank {
    Spelling,
    Conjunction,
    Removal,
}

fn repair_at_rank<T: Eq>(
    text: &str,
    at: &dyn Fn(usize) -> Position,
    parse: impl Fn(&str, &dyn Fn(usize) -> Position) -> Option<T>,
    rank: Rank,
) -> Result<Repair<T>, Vec<T>> {
    let mut readings = Vec::new();
    let mut first: Option<(T, Hint, Position)> = None;
    let mut disagree = false;
    let mut try_edit = |range: Range<usize>, replacement: &str, hint| {
        let mut edited = String::from(&text[..range.start]);
        edited.push_str(replacement);
        edited.push_str(&text[range.end..]);

        // A constant position lets the parser compare meanings independently
        // of which original words survived. Only successful edits parse twice.
        if let Some(meaning) = parse(&edited, &|_| at(0))
            && let Some(reading) = parse(&edited, &|offset| {
                let end = range.start + replacement.len();
                at(if offset < range.start {
                    offset
                } else if offset < end {
                    range.start
                } else {
                    range.end + (offset - end)
                })
            })
        {
            match &first {
                None => {
                    let edited = range.end - text[range].trim_start().len();
                    first = Some((meaning, hint, at(edited)));
                }
                Some((original, ..)) => disagree |= *original != meaning,
            }
            if !readings.contains(&reading) {
                readings.push(reading);
            }
            true
        } else {
            false
        }
    };

    let separator = |ch: char| ch.is_whitespace() || matches!(ch, ',' | '(' | ')');
    let mut start = 0;
    let mut last = None;
    for chunk in text.split_inclusive(separator) {
        let word = chunk.trim_end_matches(separator);
        let range = start..start + word.len();
        start += chunk.len();
        if word.is_empty() {
            continue;
        }
        last = Some(range.start);

        match rank {
            Rank::Spelling => {
                let lower = word.to_lowercase();
                let mut is_keyword = false;
                for keyword in KEYWORDS {
                    if word != keyword && (lower == keyword || one_edit_apart(word, keyword)) {
                        is_keyword |= try_edit(
                            range.clone(),
                            keyword,
                            Hint::Keyword {
                                written: word.to_owned(),
                                keyword,
                            },
                        );
                    }
                }
                // Do not turn syntax into a name: repairing `wiht` means
                // `with`, and flipping `is` in a broken list is not a name edit.
                if !is_keyword
                    && !KEYWORDS.contains(&word)
                    && let Some((changed, hint)) = change_first_case(word)
                {
                    try_edit(range, &changed, hint);
                }
            }
            Rank::Removal => {
                try_edit(removal(text, range), "", Hint::RemoveWord(word.to_owned()));
            }
            Rank::Conjunction => {}
        }
    }
    if matches!(rank, Rank::Conjunction)
        && let Some(last) = last.filter(|&last| last > 0)
    {
        let after_comma = text[..last].ends_with(',');
        let or = if after_comma { " or " } else { "or " };
        let and = if after_comma { " and " } else { "and " };
        try_edit(last..last, or, Hint::AddOr);
        try_edit(last..last, and, Hint::AddAnd);
    }

    match first {
        Some((_, hint, edited_at)) if !disagree => readings
            .into_iter()
            .next()
            .map(|reading| Repair {
                reading,
                hint,
                edited_at,
            })
            .ok_or_else(Vec::new),
        _ => Err(readings),
    }
}

fn change_first_case(word: &str) -> Option<(String, Hint)> {
    // A near miss on the prose marker has its own hint.
    if word.eq_ignore_ascii_case("Rule:") {
        return None;
    }
    let mut chars = word.chars();
    let first = chars.next()?;
    let mut changed: String = if first.is_lowercase() {
        first.to_uppercase().collect()
    } else if first.is_uppercase() {
        first.to_lowercase().collect()
    } else {
        return None;
    };
    changed.push_str(chars.as_str());
    let hint = if first.is_lowercase() {
        Hint::Capitalize(changed.clone())
    } else {
        Hint::Lowercase(changed.clone())
    };
    Some((changed, hint))
}

fn removal(text: &str, word: Range<usize>) -> Range<usize> {
    // Leave list and singular punctuation in place when removing a word.
    if word.end == text.len() {
        text[..word.start].trim_end().len()..word.end
    } else {
        word.start..text.len() - text[word.end..].trim_start().len()
    }
}

/// Hints that do not apply a repair to the reading.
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
