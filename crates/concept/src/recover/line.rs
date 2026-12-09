//! One-edit repairs for parsed lines.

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
    match repair(text, at, parse, LineForm::State) {
        Some((reading, edit)) => StateForm::Edited(reading, edit),
        None => StateForm::Unread,
    }
}

#[derive(Clone, Copy)]
pub(crate) enum LineForm {
    State,
    Signature,
    Refusal,
}

impl LineForm {
    fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::State => &KEYWORDS,
            Self::Signature => &["optional", "many", "set", "seq", "of"],
            Self::Refusal => &["when"],
        }
    }
}

pub(crate) fn repair<T: PartialEq>(
    text: &str,
    at: &dyn Fn(usize) -> Position,
    parse: impl Fn(&str, &dyn Fn(usize) -> Position) -> Option<T>,
    form: LineForm,
) -> Option<(T, Edit)> {
    for rank in [Rank::Spelling, Rank::Insertion, Rank::Removal] {
        match repair_at_rank(text, at, &parse, rank, form) {
            Repair::None => {}
            Repair::Ambiguous => break,
            Repair::Found(reading, edit) => return Some((reading, edit)),
        }
    }
    None
}

enum Repair<T> {
    None,
    Ambiguous,
    Found(T, Edit),
}

#[derive(Clone, Copy)]
enum Rank {
    Spelling,
    Insertion,
    Removal,
}

fn repair_at_rank<T: PartialEq>(
    text: &str,
    at: &dyn Fn(usize) -> Position,
    parse: impl Fn(&str, &dyn Fn(usize) -> Position) -> Option<T>,
    rank: Rank,
    form: LineForm,
) -> Repair<T> {
    let mut first: Option<(T, T, Edit)> = None;
    let mut disagree = false;
    let mut try_edit = |range: Range<usize>, replacement: &str, hint| {
        let mut edited = String::from(&text[..range.start]);
        edited.push_str(replacement);
        edited.push_str(&text[range.end..]);

        // Ignore source positions when comparing repaired meanings.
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

    let separator = |ch: char| {
        ch.is_whitespace()
            || matches!(ch, ',' | '(' | ')')
            || (matches!(form, LineForm::Signature) && ch == ':')
    };
    let starts_line = !matches!(form, LineForm::State) || grammar::starts_state_line(text);
    let keywords = form.keywords();
    let mut start = 0;
    for chunk in text.split_inclusive(separator) {
        if start > 0 && !starts_line {
            break;
        }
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
                for &keyword in keywords {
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
                // A keyword repair must not compete with a name repair.
                if !is_keyword
                    && !keywords.contains(&word)
                    && let Some((changed, hint)) = change_first_case(word)
                {
                    try_edit(range, &changed, hint);
                }
            }
            Rank::Removal => {
                try_edit(removal(text, range), "", Edit::RemoveWord(word.to_owned()));
            }
            Rank::Insertion => {
                let keywords: &[_] = match form {
                    LineForm::State if range.start == 0 => &["a"],
                    LineForm::State => &["of", "that", "is", "or", "and"],
                    LineForm::Signature => &["of"],
                    LineForm::Refusal => &[],
                };
                for &keyword in keywords {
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
                if matches!(form, LineForm::State) {
                    if text[..range.start].ends_with('(') && !text.contains(')') {
                        try_edit(range.end..range.end, ")", Edit::CloseSingular);
                    } else if text[range.end..].starts_with(')') && !text.contains('(') {
                        try_edit(range.start..range.start, "(", Edit::OpenSingular);
                    }
                }
            }
        }
    }

    match first {
        Some((_, reading, edit)) if !disagree => Repair::Found(reading, edit),
        Some(_) => Repair::Ambiguous,
        None => Repair::None,
    }
}

fn change_first_case(word: &str) -> Option<(String, Edit)> {
    // `Rule:` has a dedicated typo hint.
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
    // Preserve punctuation so removal edits only one word.
    if word.end == text.len() {
        text[..word.start].trim_end().len()..word.end
    } else {
        word.start..text.len() - text[word.end..].trim_start().len()
    }
}

pub(crate) fn repair_first_keyword<'a, T>(
    text: &'a str,
    keyword: &str,
    at: &dyn Fn(usize) -> Position,
    parse: impl FnOnce(&str, &dyn Fn(usize) -> Position) -> Option<T>,
) -> Option<(&'a str, T)> {
    let (word, rest) = text.split_once(' ')?;
    if word == keyword || !near_keyword(&word.to_lowercase(), keyword) {
        return None;
    }
    let reading = parse(&format!("{keyword} {rest}"), &|offset| {
        at(if offset < keyword.len() {
            0
        } else {
            word.len() + (offset - keyword.len())
        })
    })?;
    Some((word, reading))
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
