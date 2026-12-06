//! Parses the line forms and turns pest's pairs into what was written.

use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;
use unicode_normalization::UnicodeNormalization;

use super::layout::Line;
use crate::Position;
use crate::problem::{Problem, ProblemKind::MalformedHeader};
use crate::recover;
use crate::written::{
    Collection, Containment, Count, Declaration, Field, FieldKind, Member, Name, Text, TopLevel,
    UniqueLine,
};

#[derive(Parser)]
#[grammar = "core/concept.pest"]
struct Grammar;

// The SSF keywords in concept.pest. Rule: is a prose marker.
pub const KEYWORDS: [&str; 11] = [
    "a", "an", "and", "is", "of", "optional", "or", "seq", "set", "unique", "with",
];

pub(super) fn starts_header(text: &str) -> bool {
    text.starts_with("concept ")
}

pub fn header(line: &Line, problems: &mut Vec<Problem>) -> Option<(Name, Vec<Name>)> {
    let text = line.parsed_text();
    if let Some(header) = parse_header(text, &|offset| line.position(offset)) {
        return Some(header);
    }
    let repaired = recover::line::header(text).and_then(|(word, corrected)| {
        let header = parse_header(&corrected, &|offset| {
            line.position(word.len() + (offset.saturating_sub("concept".len())))
        })?;
        Some((word, header))
    });
    problems.push(
        MalformedHeader(repaired.as_ref().map(|(word, _)| (*word).into())).at(line.position(0)),
    );
    repaired.map(|(_, header)| header)
}

fn parse_header(text: &str, at: &dyn Fn(usize) -> Position) -> Option<(Name, Vec<Name>)> {
    let header = Grammar::parse(Rule::header, text).ok()?.next()?;
    let name = name_of(&child(&header, Rule::type_name)?, at);
    let parameters = match child(&header, Rule::parameters) {
        Some(pair) => names(pair, at)?,
        None => Vec::new(),
    };
    Some((name, parameters))
}

pub fn top_line(text: &str, at: &dyn Fn(usize) -> Position) -> Option<TopLevel> {
    let pair = Grammar::parse(Rule::top_line, text).ok()?.next()?;
    match pair.as_rule() {
        Rule::declaration => declaration(pair, at).map(TopLevel::Declaration),
        Rule::containment => containment(pair, at).map(TopLevel::Containment),
        Rule::rule_line => rule_text(pair, at).map(TopLevel::Rule),
        _ => None,
    }
}

pub fn member_line(text: &str, at: &dyn Fn(usize) -> Position) -> Option<Member> {
    let pair = Grammar::parse(Rule::member_line, text).ok()?.next()?;
    match pair.as_rule() {
        Rule::field | Rule::classification => field(pair, at).map(Member::Field),
        Rule::unique_line => {
            names(pair, at).map(|fields| Member::Unique(UniqueLine { fields, at: at(0) }))
        }
        Rule::rule_line => rule_text(pair, at).map(Member::Rule),
        _ => None,
    }
}

pub(crate) fn starts_state_line(text: &str) -> bool {
    text.starts_with("Rule:")
        || text
            .split_once(' ')
            .is_some_and(|(word, _)| matches!(word, "a" | "an" | "unique"))
}

pub(super) fn starts_classification(text: &str) -> bool {
    Grammar::parse(Rule::classification_head, text).is_ok()
}

pub fn wrapped_classification(text: &str, at: &dyn Fn(usize) -> Position) -> Option<Field> {
    let pair = Grammar::parse(Rule::classification_line, text)
        .ok()?
        .next()?;
    field(pair, at)
}

fn declaration(pair: Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Option<Declaration> {
    let count = if child(&pair, Rule::set_of).is_some() {
        Count::Set
    } else if child(&pair, Rule::seq_of).is_some() {
        Count::Seq
    } else if child(&pair, Rule::optional).is_some() {
        Count::Optional
    } else {
        Count::One
    };
    Some(Declaration {
        count,
        words: names(child(&pair, Rule::type_words)?, at)?,
        singular: child(&pair, Rule::type_name).map(|part| name_of(&part, at)),
        with: child(&pair, Rule::with).is_some(),
        members: Vec::new(),
        at: at(0),
    })
}

fn containment(pair: Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Option<Containment> {
    Some(Containment {
        subject: names(child(&pair, Rule::type_words)?, at)?,
        target: name_of(&child(&pair, Rule::type_name)?, at),
        at: at(0),
    })
}

fn field(pair: Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Option<Field> {
    let type_name = || child(&pair, Rule::type_name).map(|part| name_of(&part, at));
    let words = || names(child(&pair, Rule::type_words)?, at);
    let collection = if child(&pair, Rule::set).is_some() {
        Some(Collection::Set)
    } else {
        child(&pair, Rule::seq).map(|_| Collection::Seq)
    };
    let kind = if let Some(collection) = collection {
        FieldKind::Collection {
            collection,
            words: words()?,
            singular: type_name(),
        }
    } else if pair.as_rule() == Rule::classification {
        FieldKind::Classification {
            type_name: type_name()?,
            values: names(child(&pair, Rule::values)?, at)?,
        }
    } else {
        FieldKind::Value { words: words()? }
    };
    Some(Field {
        optional: child(&pair, Rule::optional).is_some(),
        unique: child(&pair, Rule::unique).is_some(),
        name: child(&pair, Rule::field_name).map(|part| name_of(&part, at)),
        kind,
        with: child(&pair, Rule::with).is_some(),
        members: Vec::new(),
        at: at(0),
    })
}

fn rule_text(pair: Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Option<Text> {
    Some(Text {
        text: child(&pair, Rule::rule_text)?.as_str().trim().to_string(),
        at: at(0),
    })
}

pub fn state_text(line: &Line) -> &str {
    // Rule prose keeps double hyphens, even at the start of the rule text.
    if line.text.starts_with("Rule:") {
        &line.text
    } else {
        line.parsed_text()
    }
}

fn child<'a>(pair: &Pair<'a, Rule>, rule: Rule) -> Option<Pair<'a, Rule>> {
    pair.clone()
        .into_inner()
        .find(|part| part.as_rule() == rule)
}

fn name_of(pair: &Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Name {
    Name {
        text: pair.as_str().nfc().collect(),
        at: at(pair.as_span().start()),
    }
}

fn names(pair: Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Option<Vec<Name>> {
    let names: Vec<_> = pair
        .into_inner()
        .filter(|part| matches!(part.as_rule(), Rule::type_name | Rule::field_reference))
        .map(|part| name_of(&part, at))
        .collect();
    (!names.is_empty()).then_some(names)
}
