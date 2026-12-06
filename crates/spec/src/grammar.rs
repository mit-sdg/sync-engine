//! Parses the line forms and turns pest's pairs into what was written.

use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;
use unicode_normalization::UnicodeNormalization;

use crate::errors::{self, Diagnostic, Position};
use crate::hints;
use crate::layout::Line;
use crate::written::{
    Collection, Containment, Count, Declaration, Field, FieldKind, Member, Name, Text, TopLevel,
    UniqueLine,
};

#[derive(Parser)]
#[grammar = "concept.pest"]
struct Grammar;

pub fn header(line: &Line) -> Result<(Name, Vec<Name>), Diagnostic> {
    let mut pairs = Grammar::parse(Rule::header, line.parsed_text())
        .map_err(|_| errors::malformed_header(line.position(0)))?;
    let header = pairs
        .next()
        .ok_or_else(|| errors::internal(line.position(0), "empty header"))?;
    let at = |offset| line.position(offset);
    let name = child(&header, Rule::type_name)
        .ok_or_else(|| errors::internal(at(0), "missing concept name"))?;
    let parameters = match child(&header, Rule::parameters) {
        Some(pair) => {
            names(pair, &at).ok_or_else(|| errors::internal(at(0), "missing parameter names"))?
        }
        None => Vec::new(),
    };
    Ok((name_of(&name, &at), parameters))
}

pub fn top_line(line: &Line) -> Result<TopLevel, Diagnostic> {
    let at = |offset| line.position(offset);
    let pair = form(Rule::top_line, state_text(line), at(0))?;
    let top = match pair.as_rule() {
        Rule::declaration => declaration(pair, &at).map(TopLevel::Declaration),
        Rule::containment => containment(pair, &at).map(TopLevel::Containment),
        Rule::rule_line => rule_text(pair, line).map(TopLevel::Rule),
        _ => None,
    };
    top.ok_or_else(|| errors::internal(at(0), "incomplete top-level form"))
}

pub fn member_line(line: &Line) -> Result<Member, Diagnostic> {
    let at = |offset| line.position(offset);
    let pair = form(Rule::member_line, state_text(line), at(0))?;
    let member = match pair.as_rule() {
        Rule::field | Rule::classification => field(pair, &at).map(Member::Field),
        Rule::unique_line => {
            names(pair, &at).map(|fields| Member::Unique(UniqueLine { fields, at: at(0) }))
        }
        Rule::rule_line => rule_text(pair, line).map(Member::Rule),
        _ => None,
    };
    member.ok_or_else(|| errors::internal(at(0), "incomplete member form"))
}

pub fn wrapped_classification(
    text: &str,
    at: impl Fn(usize) -> Position,
) -> Result<Field, Diagnostic> {
    let pair = form(Rule::classification_line, text, at(0))?;
    field(pair, &at).ok_or_else(|| errors::internal(at(0), "incomplete classification"))
}

fn form(rule: Rule, text: &str, at: Position) -> Result<Pair<'_, Rule>, Diagnostic> {
    let top_level = rule == Rule::top_line;
    let mut pairs = Grammar::parse(rule, text)
        .map_err(|_| errors::unrecognized_line(at, top_level, hints::for_line(text, top_level)))?;
    pairs
        .next()
        .ok_or_else(|| errors::internal(at, "empty line form"))
}

fn declaration(pair: Pair<Rule>, at: &impl Fn(usize) -> Position) -> Option<Declaration> {
    let mut count = Count::One;
    let mut words = None;
    let mut singular = None;
    let mut with = false;
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::set_of => count = Count::Set,
            Rule::seq_of => count = Count::Seq,
            Rule::optional => count = Count::Optional,
            Rule::type_words => words = names(part, at),
            Rule::type_name => singular = Some(name_of(&part, at)),
            Rule::with => with = true,
            _ => {}
        }
    }
    Some(Declaration {
        count,
        words: words?,
        singular,
        with,
        members: Vec::new(),
        at: at(0),
    })
}

fn containment(pair: Pair<Rule>, at: &impl Fn(usize) -> Position) -> Option<Containment> {
    Some(Containment {
        subject: names(child(&pair, Rule::type_words)?, at)?,
        target: name_of(&child(&pair, Rule::type_name)?, at),
        at: at(0),
    })
}

fn field(pair: Pair<Rule>, at: &impl Fn(usize) -> Position) -> Option<Field> {
    let classification = pair.as_rule() == Rule::classification;
    let mut optional = false;
    let mut unique = false;
    let mut name = None;
    let mut collection = None;
    let mut words = None;
    let mut type_name = None;
    let mut values = None;
    let mut with = false;
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::optional => optional = true,
            Rule::unique => unique = true,
            Rule::field_name => name = Some(name_of(&part, at)),
            Rule::set => collection = Some(Collection::Set),
            Rule::seq => collection = Some(Collection::Seq),
            Rule::type_words => words = names(part, at),
            Rule::type_name => type_name = Some(name_of(&part, at)),
            Rule::values => values = names(part, at),
            Rule::with => with = true,
            _ => {}
        }
    }
    let kind = if let Some(collection) = collection {
        FieldKind::Collection {
            collection,
            words: words?,
            singular: type_name,
        }
    } else if classification {
        FieldKind::Classification {
            type_name: type_name?,
            values: values?,
        }
    } else {
        FieldKind::Value { words: words? }
    };
    Some(Field {
        optional,
        unique,
        name,
        kind,
        with,
        members: Vec::new(),
        at: at(0),
    })
}

fn rule_text(pair: Pair<Rule>, line: &Line) -> Option<Text> {
    Some(Text {
        text: child(&pair, Rule::rule_text)?.as_str().trim().to_string(),
        at: line.position(0),
    })
}

fn state_text(line: &Line) -> &str {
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

fn name_of(pair: &Pair<Rule>, at: &impl Fn(usize) -> Position) -> Name {
    Name {
        text: pair.as_str().nfc().collect(),
        at: at(pair.as_span().start()),
    }
}

fn names(pair: Pair<Rule>, at: &impl Fn(usize) -> Position) -> Option<Vec<Name>> {
    let names: Vec<_> = pair
        .into_inner()
        .filter(|part| matches!(part.as_rule(), Rule::type_name | Rule::field_reference))
        .map(|part| name_of(&part, at))
        .collect();
    (!names.is_empty()).then_some(names)
}
