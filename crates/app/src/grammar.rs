//! Parses application line forms.

use pest::Parser;
use pest::error::InputLocation;
use pest::iterators::Pair;
use pest_derive::Parser;
use source::Line;

use crate::written::{Binding, Instance, QualifiedType};
use crate::{Name, Position};

#[derive(Parser)]
#[grammar = "app.pest"]
struct Grammar;

pub(crate) fn is_section(text: &str) -> bool {
    Grammar::parse(Rule::section, text).is_ok()
}

pub(crate) fn header(line: Line<'_>, text: &str) -> Result<Name, Position> {
    form(Rule::header, line, text)?
        .into_inner()
        .next()
        .map(|pair| name(pair, line))
        .ok_or_else(|| line.position(0))
}

pub(crate) fn instance(line: Line<'_>, text: &str) -> Result<Instance, Position> {
    parse_instance(form(Rule::instance, line, text)?, line).ok_or_else(|| line.position(0))
}

pub(crate) fn recover_instance(line: Line<'_>, text: &str) -> Option<Instance> {
    instance_head(form(Rule::instance_head, line, text).ok()?, line)
}

fn form<'a>(rule: Rule, line: Line<'_>, text: &'a str) -> Result<Pair<'a, Rule>, Position> {
    Grammar::parse(rule, text)
        .map_err(|error| {
            let (InputLocation::Pos(offset) | InputLocation::Span((offset, _))) = error.location;
            line.position(offset)
        })?
        .next()
        .ok_or_else(|| line.position(0))
}

fn parse_instance(pair: Pair<'_, Rule>, line: Line<'_>) -> Option<Instance> {
    let mut children = pair.into_inner();
    let mut instance = instance_head(children.next()?, line)?;
    instance.bindings = Some(match children.next() {
        Some(pair) if pair.as_rule() == Rule::bindings => pair
            .into_inner()
            .map(|pair| binding(pair, line))
            .collect::<Option<Vec<_>>>()?,
        _ => Vec::new(),
    });
    Some(instance)
}

fn instance_head(pair: Pair<'_, Rule>, line: Line<'_>) -> Option<Instance> {
    let mut names = pair.into_inner();
    Some(Instance {
        concept: name(names.next()?, line),
        alias: names.next().map(|pair| name(pair, line)),
        bindings: None,
    })
}

fn binding(pair: Pair<'_, Rule>, line: Line<'_>) -> Option<Binding> {
    let mut parts = pair.into_inner();
    Some(Binding {
        parameter: name(parts.next()?, line),
        types: parts
            .map(|pair| {
                let mut names = pair.into_inner();
                Some(QualifiedType {
                    instance: name(names.next()?, line),
                    member: name(names.next()?, line),
                })
            })
            .collect::<Option<Vec<_>>>()?,
    })
}

fn name(pair: Pair<'_, Rule>, line: Line<'_>) -> Name {
    Name {
        text: pair.as_str().to_owned(),
        at: line.position(pair.as_span().start()),
    }
}
