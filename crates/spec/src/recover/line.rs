//! One-edit repairs for state lines, the header, and section headings.

use std::ops::Range;

use crate::core::{
    grammar::{self, KEYWORDS},
    layout::SectionName,
    one_edit_apart,
    tree::Forms,
    wrap::StateForm,
};
use crate::{Position, problem::Edit};

pub(crate) fn state(text: &str, at: &dyn Fn(usize) -> Position, depth: usize) -> StateForm {
    let parse = |text: &str, at: &dyn Fn(usize) -> Position| {
        // An edit must parse in the written position.
        if depth <= 1 {
            grammar::top_line(text, at).map(|top| Forms {
                top: Some(top),
                member: None,
            })
        } else {
            grammar::member_line(text, at).map(|member| Forms {
                top: None,
                member: Some(member),
            })
        }
    };
    for rank in [Rank::Spelling, Rank::Insertion, Rank::Removal] {
        match repair_at_rank(text, at, parse, rank) {
            Repair::None => {}
            Repair::Ambiguous => break,
            Repair::Found(reading, edit) => return StateForm::Edited(*reading, edit),
        }
    }
    StateForm::Unread {
        opens: text.ends_with(" with"),
    }
}

enum Repair {
    None,
    Ambiguous,
    Found(Box<Forms>, Edit),
}

#[derive(Clone, Copy)]
enum Rank {
    Spelling,
    Insertion,
    Removal,
}

fn repair_at_rank(
    text: &str,
    at: &dyn Fn(usize) -> Position,
    parse: impl Fn(&str, &dyn Fn(usize) -> Position) -> Option<Forms>,
    rank: Rank,
) -> Repair {
    let mut first: Option<(Forms, Forms, Edit)> = None;
    let mut disagree = false;
    let mut try_edit = |range: Range<usize>, replacement: &str, hint| {
        let mut edited = String::from(&text[..range.start]);
        edited.push_str(replacement);
        edited.push_str(&text[range.end..]);

        // A constant position lets the parser compare meanings independently
        // of which original words survived.
        if let Some(meaning) = parse(&edited, &|_| at(0)) {
            match &first {
                None => {
                    let end = range.start + replacement.len();
                    if let Some(reading) = parse(&edited, &|offset| {
                        at(if offset < range.start {
                            offset
                        } else if offset < end {
                            range.start
                        } else {
                            range.end + (offset - end)
                        })
                    }) {
                        first = Some((meaning, reading, hint));
                    }
                }
                Some((original, ..)) => disagree |= *original != meaning,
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
        Some((_, reading, edit)) if !disagree => Repair::Found(Box::new(reading), edit),
        Some(_) => Repair::Ambiguous,
        None => Repair::None,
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

pub(crate) fn header(text: &str) -> Option<(&str, String)> {
    let (word, rest) = text.split_once(' ')?;
    (word != "concept" && near_keyword(&word.to_lowercase(), "concept"))
        .then(|| (word, format!("concept {rest}")))
}

fn near_keyword(text: &str, keyword: &str) -> bool {
    text == keyword || one_edit_apart(text, keyword)
}

pub(crate) fn heading(text: &str) -> Option<SectionName> {
    let first = text.split_whitespace().next()?;
    let lower = text.to_lowercase();
    SectionName::all()
        .find(|name| name.keyword() == first)
        .or_else(|| SectionName::all().find(|name| near_keyword(&lower, name.keyword())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::layout;

    #[test]
    fn a_near_miss_heading_keeps_its_body() {
        use SectionName::*;
        for (source, section, body) in [
            (
                "purpse\n  Let authors publish drafts.",
                Purpose,
                "Let authors publish drafts.",
            ),
            (
                "concept Publishing\nState\n  a set of Drafts",
                State,
                "a set of Drafts",
            ),
            (
                "concept Publishing\nstate\nprincipel\n  Ari publishes.",
                Principle,
                "Ari publishes.",
            ),
            (
                "concept Publishing\nstate\n  a set of Items\nstates\n  a set of Notes",
                State,
                "a set of Notes",
            ),
            (
                "concept Publishing\npurpose Lets users do things.\n  Let authors publish drafts.",
                Purpose,
                "Let authors publish drafts.",
            ),
        ] {
            let layout = layout::read(source, &mut Vec::new());
            assert_eq!(
                layout.sections(section).last().unwrap().prose().text,
                body,
                "{source}"
            );
        }
    }
}
