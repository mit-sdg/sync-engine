//! Parses the written line forms.

use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;
use unicode_normalization::UnicodeNormalization;

use super::layout::Line;
use crate::Position;
use crate::problem::{Edit, Problem, ProblemKind::*};
use crate::recover::{self, line::LineForm};
use crate::written::{
    Collection, Containment, Count, Declaration, Field, FieldKind, Member, Name, Outputs, Part,
    QueryShape, Refusal, Signature, Text, TopLevel, UniqueLine,
};

#[derive(Parser)]
#[grammar = "core/concept.pest"]
struct Grammar;

// `Rule:` marks prose rather than acting as a keyword.
pub const KEYWORDS: [&str; 11] = [
    "a", "an", "and", "is", "of", "optional", "or", "seq", "set", "unique", "with",
];

pub(super) fn starts_header(text: &str) -> bool {
    text.starts_with("concept ")
}

pub fn header(line: &Line, problems: &mut Vec<Problem>) -> Option<(Name, Vec<Name>)> {
    let text = line.parsed_text();
    let at = |offset| line.position(offset);
    if let Some(header) = parse_header(text, &at) {
        return Some(header);
    }
    let repaired = recover::line::repair_first_keyword(text, "concept", &at, parse_header);
    problems.push(MalformedHeader(repaired.as_ref().map(|(word, _)| (*word).into())).at(at(0)));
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

pub(super) fn is_signature(text: &str) -> bool {
    Grammar::parse(Rule::signature_line, text).is_ok_and(|mut pairs| pairs.next().is_some())
}

pub(super) fn starts_signature(text: &str) -> bool {
    Grammar::parse(Rule::signature_start, text).is_ok()
}

pub(super) fn starts_directive(text: &str) -> bool {
    Grammar::parse(Rule::refusal_start, text).is_ok()
        || Grammar::parse(Rule::reserved_where, text).is_ok()
}

pub(super) fn signature(line: &Line, problems: &mut Vec<Problem>) -> Option<Signature> {
    let text = line.parsed_text();
    let at = |offset| line.position(offset);
    if let Some(signature) = parse_signature(text, &at) {
        return Some(signature);
    }
    let repair = recover::line::repair(text, &at, parse_signature, LineForm::Signature);
    let (reading, edit) = repair.unzip();
    problems.push(MalformedSignature(edit.map(Box::new)).at(at(0)));
    reading
}

fn parse_signature(text: &str, at: &dyn Fn(usize) -> Position) -> Option<Signature> {
    let pair = Grammar::parse(Rule::signature_line, text).ok()?.next()?;
    let outputs = if let Some(outputs) = child(&pair, Rule::outputs) {
        let shape = if child(&outputs, Rule::optional).is_some() {
            QueryShape::Optional
        } else if child(&outputs, Rule::many).is_some() {
            QueryShape::Many
        } else {
            QueryShape::One
        };
        Some(Outputs {
            shape,
            parts: parts(child(&outputs, Rule::parts)?, at)?,
            at: at(outputs.as_span().start()),
        })
    } else {
        None
    };
    Some(Signature {
        name: name_of(&child(&pair, Rule::signature_name)?, at),
        inputs: parts(child(&pair, Rule::parts)?, at)?,
        outputs,
        refusals: Vec::new(),
        prose: Vec::new(),
    })
}

fn parts(pair: Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Option<Vec<Part>> {
    pair.into_inner()
        .map(|part| {
            Some(Part {
                name: child(&part, Rule::part_name).map(|name| name_of(&name, at)),
                count: count(&part),
                words: names(child(&part, Rule::type_words)?, at)?,
                at: at(part.as_span().start()),
            })
        })
        .collect()
}

pub(super) enum Behavior {
    Refusal(Refusal),
    Prose(Text),
}

pub(super) fn behavior(line: &Line, problems: &mut Vec<Problem>) -> Option<Behavior> {
    let text = line.source.text;
    let at = |offset| line.position(offset);
    let pair = Grammar::parse(Rule::behavior_line, text).ok()?.next()?;
    match pair.as_rule() {
        Rule::refusal_line => refusal(pair, &at).map(Behavior::Refusal),
        Rule::reserved_where => {
            problems.push(ReservedWhere.at(at(0)));
            None
        }
        Rule::refusal_start | Rule::behavior_prose => {
            let keyword = "refuses";
            let repair = if let Some((word, refusal)) =
                recover::line::repair_first_keyword(text, keyword, &at, parse_refusal)
            {
                Some((
                    refusal,
                    Edit::Keyword {
                        written: word.to_owned(),
                        keyword,
                    },
                ))
            } else if pair.as_rule() == Rule::refusal_start {
                recover::line::repair(text, &at, parse_refusal, LineForm::Refusal)
            } else {
                return Some(Behavior::Prose(text_of(&pair, &at)));
            };
            let (reading, edit) = repair.unzip();
            problems.push(MalformedRefusal(edit.map(Box::new)).at(at(0)));
            reading.map(Behavior::Refusal)
        }
        _ => None,
    }
}

fn parse_refusal(text: &str, at: &dyn Fn(usize) -> Position) -> Option<Refusal> {
    refusal(Grammar::parse(Rule::refusal_line, text).ok()?.next()?, at)
}

fn refusal(pair: Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Option<Refusal> {
    Some(Refusal {
        code: name_of(&child(&pair, Rule::signature_name)?, at),
        when: child(&pair, Rule::when_text).map(|text| text_of(&text, at)),
        at: at(0),
    })
}

fn text_of(pair: &Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Text {
    Text {
        text: pair.as_str().to_owned(),
        at: at(pair.as_span().start()),
    }
}

fn count(pair: &Pair<Rule>) -> Count {
    if child(pair, Rule::set_of).is_some() {
        Count::Set
    } else if child(pair, Rule::seq_of).is_some() {
        Count::Seq
    } else if child(pair, Rule::optional).is_some() {
        Count::Optional
    } else {
        Count::One
    }
}

fn declaration(pair: Pair<Rule>, at: &dyn Fn(usize) -> Position) -> Option<Declaration> {
    Some(Declaration {
        count: count(&pair),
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

pub fn state_text<'a>(line: &Line<'a>) -> &'a str {
    // Double hyphens belong to the prose in `Rule:` lines.
    if line.source.text.starts_with("Rule:") {
        line.source.text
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
