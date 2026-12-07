mod declarations;
mod expressions;
mod steps;

use pest::{Parser, error::InputLocation, iterators::Pair};
use pest_derive::Parser;

use crate::{Position, layout::Line, written::*};

#[derive(Parser)]
#[grammar = "grammar/composition.pest"]
struct CompositionParser;

#[derive(Clone)]
pub(super) struct Node<'a> {
    line: &'a Line<'a>,
    pair: Pair<'a, Rule>,
}

impl<'a> Node<'a> {
    pub fn rule(&self) -> Rule {
        self.pair.as_rule()
    }

    pub fn at(&self) -> Position {
        let text = self.pair.as_str();
        let leading = text.len() - text.trim_start().len();
        self.line.position(self.pair.as_span().start() + leading)
    }

    fn text(&self) -> &'a str {
        self.pair.as_str()
    }

    pub fn children(self) -> impl Iterator<Item = Self> {
        self.pair.into_inner().map(move |pair| Self {
            line: self.line,
            pair,
        })
    }

    pub fn first(self) -> Option<Self> {
        self.children().next()
    }

    fn name(&self) -> Name {
        self.locate(self.text().to_owned())
    }

    fn quoted(&self) -> Located<String> {
        let text = self.text();
        let inner = text
            .strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .unwrap_or(text);
        self.locate(inner.to_owned())
    }

    pub fn locate<T>(&self, value: T) -> Located<T> {
        Located {
            at: self.at(),
            value,
        }
    }
}

pub(super) fn parse<'a>(line: &'a Line<'a>, rule: Rule) -> Result<Node<'a>, Position> {
    match CompositionParser::parse(rule, &line.text) {
        Ok(mut pairs) => pairs
            .next()
            .map(|pair| Node { pair, line })
            .ok_or(line.position(0)),
        Err(error) => {
            let offset = match error.location {
                InputLocation::Pos(offset) | InputLocation::Span((offset, _)) => offset,
            };
            Err(line.position(offset))
        }
    }
}

pub(super) fn starts(text: &str, rule: Rule) -> bool {
    CompositionParser::parse(rule, text).is_ok()
}

pub(super) fn continuation(text: &str) -> Option<Rule> {
    CompositionParser::parse(Rule::continuation, text)
        .ok()?
        .next()?
        .into_inner()
        .next()
        .map(|pair| pair.as_rule())
}
