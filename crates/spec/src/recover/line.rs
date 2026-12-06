//! One-edit repairs for state lines and near-miss section headings.

use std::ops::Range;

use crate::core::{
    grammar::{self, KEYWORDS},
    layout::SectionName,
    one_edit_apart,
    tree::Forms,
    wrap::{Site, StateForm, classification},
};
use crate::{Position, problem::Edit};

pub(crate) fn state(
    text: &str,
    at: &dyn Fn(usize) -> Position,
    site: Site<'_>,
) -> Option<StateForm> {
    let repaired = repair(text, at, |text, at| match site {
        // An edit must parse in the written position.
        Site::Line(depth) if depth <= 1 => grammar::top_line(text, at).map(|top| Forms {
            top: Some(top),
            member: None,
        }),
        Site::Line(_) => grammar::member_line(text, at).map(|member| Forms {
            top: None,
            member: Some(member),
        }),
        Site::Wrap(_) => grammar::wrapped_classification(text, at).map(classification),
    });
    match repaired {
        Ok(repair) => {
            let at = if matches!(site, Site::Line(_)) {
                at(0)
            } else {
                repair.edited_at
            };
            Some(StateForm::Edited(repair.reading, at, repair.edit))
        }
        Err(readings) => {
            if readings.is_empty()
                && matches!(site, Site::Wrap(head) if !head.ends_with(" is") && !head.ends_with(','))
            {
                return None;
            }
            Some(StateForm::Unread {
                readings,
                opens: text.ends_with(" with"),
            })
        }
    }
}

struct Repair<T> {
    pub reading: T,
    pub edit: Edit,
    pub edited_at: Position,
}

/// Use a repair only when every edit that parses has the same reading.
fn repair<T: Eq>(
    text: &str,
    at: &dyn Fn(usize) -> Position,
    parse: impl Fn(&str, &dyn Fn(usize) -> Position) -> Option<T>,
) -> Result<Repair<T>, Vec<T>> {
    for rank in [Rank::Spelling, Rank::Insertion, Rank::Removal] {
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
    Insertion,
    Removal,
}

fn repair_at_rank<T: Eq>(
    text: &str,
    at: &dyn Fn(usize) -> Position,
    parse: impl Fn(&str, &dyn Fn(usize) -> Position) -> Option<T>,
    rank: Rank,
) -> Result<Repair<T>, Vec<T>> {
    let mut readings = Vec::new();
    let mut first: Option<(T, Edit, Position)> = None;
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
                    // When a wrap omits `is` at the join, point to the
                    // end of the head rather than its first continuation value.
                    let edited = if matches!(hint, Edit::InsertKeyword("is"))
                        && edited > 0
                        && at(edited - 1).line != at(edited).line
                    {
                        edited - 1
                    } else {
                        edited
                    };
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
    for chunk in text.split_inclusive(separator) {
        let word = chunk.trim_end_matches(separator);
        let range = start..start + word.len();
        start += chunk.len();
        if word.is_empty() {
            continue;
        }
        match rank {
            Rank::Spelling => {
                let lower = word.to_lowercase();
                let mut is_keyword = false;
                for keyword in KEYWORDS {
                    if word != keyword && (lower == keyword || one_edit_apart(word, keyword)) {
                        is_keyword |= try_edit(
                            range.clone(),
                            keyword,
                            Edit::Keyword {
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
                try_edit(removal(text, range), "", Edit::RemoveWord(word.to_owned()));
            }
            Rank::Insertion => {
                for keyword in ["a", "an", "of", "is", "or", "and"] {
                    let space = if text[..range.start].ends_with(',') {
                        " "
                    } else {
                        ""
                    };
                    try_edit(
                        range.start..range.start,
                        &format!("{space}{keyword} "),
                        Edit::InsertKeyword(keyword),
                    );
                }
                // The grammar requires a single word inside the singular.
                if text[..range.start].ends_with('(') && !text.contains(')') {
                    try_edit(range.end..range.end, ")", Edit::CloseSingular);
                } else if text[range.end..].starts_with(')') && !text.contains('(') {
                    try_edit(range.start..range.start, "(", Edit::OpenSingular);
                }
            }
        }
    }

    match first {
        Some((_, hint, edited_at)) if !disagree => readings
            .into_iter()
            .next()
            .map(|reading| Repair {
                reading,
                edit: hint,
                edited_at,
            })
            .ok_or_else(Vec::new),
        _ => Err(readings),
    }
}

fn change_first_case(word: &str) -> Option<(String, Edit)> {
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
        Edit::Capitalize(changed.clone())
    } else {
        Edit::Lowercase(changed.clone())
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

pub(crate) fn heading(text: &str) -> Option<SectionName> {
    let first = text.split_whitespace().next()?;
    let lower = text.to_lowercase();
    SectionName::all()
        .find(|name| name.keyword() == first)
        .or_else(|| {
            SectionName::all()
                .find(|name| lower == name.keyword() || one_edit_apart(&lower, name.keyword()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, core::layout};

    #[test]
    fn a_misspelled_first_heading_keeps_its_body_when_the_header_is_missing() {
        let source = "purpse\n  Let authors publish drafts.\nprinciple\nstate\nactions\n";
        let diagnostic = &crate::read(source).diagnostics;
        assert!(
            matches!(&diagnostic[..], [d] if d.kind == Kind::UnknownSection
            && d.at == Position { line: 1, column: 1 })
        );
        let layout = layout::read(source, &mut Vec::new());
        assert_eq!(
            layout.section(SectionName::Purpose).unwrap().prose().text,
            "Let authors publish drafts."
        );
    }
}
