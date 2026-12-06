//! Reads single lines with the grammar in `concept.pest` and turns pest's
//! parse tree into "what was written". This is the only module that sees pest.
//!
//! Every walk is a loop over the parts the grammar allows, so an unexpected
//! shape is skipped or reported as an internal error, never a panic. Blocks
//! (the lines under a line) are not read here; see `state.rs`.

use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;

use crate::errors::{self, Diagnostic};
use crate::hints;
use crate::lines::Line;
use crate::written::{
    Classification, Collection, Containment, Count, Declaration, Field, FieldKind, Member, Name,
    RuleLine, TopLevel, UniqueLine,
};

#[derive(Parser)]
#[grammar = "concept.pest"]
struct Grammar;

/// Reads the header: `concept Name [Parameter, ...]`.
pub fn header(line: &Line, diagnostics: &mut Vec<Diagnostic>) -> Option<(Name, Vec<Name>)> {
    let Ok(mut pairs) = Grammar::parse(Rule::header, &line.text) else {
        diagnostics.push(errors::malformed_header(line.position(0)));
        return None;
    };
    let Some(header) = pairs.next() else {
        diagnostics.push(errors::internal(line.position(0), "empty header"));
        return None;
    };
    let mut name = None;
    let mut parameters = Vec::new();
    for part in header.into_inner() {
        match part.as_rule() {
            Rule::type_name => name = Some(name_of(&part, line)),
            Rule::parameters => parameters = names_in(part, line),
            _ => {}
        }
    }
    Some((name?, parameters))
}

/// Reads a line directly under `state`. A declaration comes back with no
/// members yet.
pub fn top_line(line: &Line, diagnostics: &mut Vec<Diagnostic>) -> Option<TopLevel> {
    let form = form(Rule::top_line, line, diagnostics)?;
    match form.as_rule() {
        Rule::declaration => Some(TopLevel::Declaration(declaration(form, line))),
        Rule::containment => Some(TopLevel::Containment(containment(form, line))),
        Rule::rule_line => Some(TopLevel::Rule(rule_line(form, line))),
        _ => {
            diagnostics.push(errors::internal(line.position(0), "unknown top-level form"));
            None
        }
    }
}

/// Reads a line inside a `with` block. A set field comes back with no members
/// yet.
pub fn member_line(line: &Line, diagnostics: &mut Vec<Diagnostic>) -> Option<Member> {
    let form = form(Rule::member_line, line, diagnostics)?;
    match form.as_rule() {
        Rule::field => Some(Member::Field(field(form, line))),
        Rule::classification => Some(Member::Classification(classification(form, line))),
        Rule::unique_line => Some(Member::Unique(unique_line(form, line))),
        Rule::rule_line => Some(Member::Rule(rule_line(form, line))),
        _ => {
            diagnostics.push(errors::internal(line.position(0), "unknown member form"));
            None
        }
    }
}

/// Parses one line with `rule` and returns the form inside it, or reports the
/// line as unrecognized.
fn form<'a>(
    rule: Rule,
    line: &'a Line,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Pair<'a, Rule>> {
    let top_level = rule == Rule::top_line;
    let Ok(mut pairs) = Grammar::parse(rule, &line.text) else {
        let hint = hints::for_line(&line.text, top_level);
        diagnostics.push(errors::unrecognized_line(line.position(0), top_level, hint));
        return None;
    };
    let form = pairs.next().and_then(|whole| whole.into_inner().next());
    if form.is_none() {
        diagnostics.push(errors::internal(line.position(0), "empty line form"));
    }
    form
}

fn declaration(pair: Pair<Rule>, line: &Line) -> Declaration {
    let mut declaration = Declaration {
        count: Count::One,
        words: Vec::new(),
        singular: None,
        with: false,
        members: Vec::new(),
        at: line.position(0),
    };
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::count => declaration.count = count_of(part),
            Rule::type_words => declaration.words = names_in(part, line),
            Rule::singular => declaration.singular = names_in(part, line).into_iter().next(),
            Rule::with => declaration.with = true,
            _ => {}
        }
    }
    declaration
}

fn count_of(pair: Pair<Rule>) -> Count {
    match pair.into_inner().next().map(|part| part.as_rule()) {
        Some(Rule::set_of) => Count::Set,
        Some(Rule::seq_of) => Count::Seq,
        Some(Rule::optional) => Count::Optional,
        _ => Count::One,
    }
}

fn containment(pair: Pair<Rule>, line: &Line) -> Containment {
    let at = line.position(0);
    let mut containment = Containment {
        subject: Vec::new(),
        target: Name {
            text: String::new(),
            at,
        },
        at,
    };
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::type_words => containment.subject = names_in(part, line),
            Rule::type_name => containment.target = name_of(&part, line),
            _ => {}
        }
    }
    containment
}

fn field(pair: Pair<Rule>, line: &Line) -> Field {
    let mut field = Field {
        optional: false,
        unique: false,
        name: None,
        kind: FieldKind::Value { words: Vec::new() },
        with: false,
        members: Vec::new(),
        at: line.position(0),
    };
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::modifier => modifiers(part, &mut field.optional, &mut field.unique),
            Rule::value_field => value_field(part, line, &mut field),
            Rule::collection_field => collection_field(part, line, &mut field),
            _ => {}
        }
    }
    field
}

fn value_field(pair: Pair<Rule>, line: &Line, field: &mut Field) {
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::field_name => field.name = Some(name_of(&part, line)),
            Rule::type_words => {
                field.kind = FieldKind::Value {
                    words: names_in(part, line),
                }
            }
            _ => {}
        }
    }
}

fn collection_field(pair: Pair<Rule>, line: &Line, field: &mut Field) {
    let mut collection = Collection::Set;
    let mut words = Vec::new();
    let mut singular = None;
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::field_name => field.name = Some(name_of(&part, line)),
            Rule::collection => collection = collection_of(part),
            Rule::type_words => words = names_in(part, line),
            Rule::singular => singular = names_in(part, line).into_iter().next(),
            Rule::with => field.with = true,
            _ => {}
        }
    }
    field.kind = FieldKind::Collection {
        collection,
        words,
        singular,
    };
}

fn modifiers(pair: Pair<Rule>, optional: &mut bool, unique: &mut bool) {
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::optional => *optional = true,
            Rule::unique => *unique = true,
            _ => {}
        }
    }
}

fn collection_of(pair: Pair<Rule>) -> Collection {
    match pair.into_inner().next().map(|part| part.as_rule()) {
        Some(Rule::seq) => Collection::Seq,
        _ => Collection::Set,
    }
}

fn classification(pair: Pair<Rule>, line: &Line) -> Classification {
    let at = line.position(0);
    let mut classification = Classification {
        optional: false,
        unique: false,
        name: None,
        type_name: Name {
            text: String::new(),
            at,
        },
        values: Vec::new(),
        at,
    };
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::modifier => modifiers(
                part,
                &mut classification.optional,
                &mut classification.unique,
            ),
            Rule::field_name => classification.name = Some(name_of(&part, line)),
            Rule::type_name => classification.type_name = name_of(&part, line),
            Rule::values => classification.values = names_in(part, line),
            _ => {}
        }
    }
    classification
}

fn unique_line(pair: Pair<Rule>, line: &Line) -> UniqueLine {
    let fields = pair
        .into_inner()
        .filter(|part| part.as_rule() == Rule::field_names)
        .flat_map(|part| names_in(part, line))
        .collect();
    UniqueLine {
        fields,
        at: line.position(0),
    }
}

fn rule_line(pair: Pair<Rule>, line: &Line) -> RuleLine {
    let text = pair
        .into_inner()
        .find(|part| part.as_rule() == Rule::rule_text)
        .map_or(String::new(), |part| part.as_str().trim().to_string());
    RuleLine {
        text,
        at: line.position(0),
    }
}

fn name_of(pair: &Pair<Rule>, line: &Line) -> Name {
    Name {
        text: pair.as_str().to_string(),
        at: line.position(pair.as_span().start()),
    }
}

/// Every type or field name directly inside `pair`.
fn names_in(pair: Pair<Rule>, line: &Line) -> Vec<Name> {
    pair.into_inner()
        .filter(|part| matches!(part.as_rule(), Rule::type_name | Rule::field_name))
        .map(|part| name_of(&part, line))
        .collect()
}
