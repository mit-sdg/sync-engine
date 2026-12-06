//! Reads a classification with its indented continuation lines.

use crate::{
    Position,
    problem::Edit,
    written::{Field, FieldKind, Member, TopLevel},
};

use super::{
    grammar,
    layout::{Line, Section},
    tree::Forms,
};

pub(crate) struct ReadLine<'a> {
    pub line: &'a Line,
    pub text: std::borrow::Cow<'a, str>,
    pub reading: StateForm,
}

pub(crate) enum StateForm {
    Parsed(Forms),
    Edited(Forms, Position, Edit),
    Unread { readings: Vec<Forms>, opens: bool },
}

pub(crate) enum Site<'a> {
    Line(usize),
    Wrap(&'a str),
}

pub(crate) type RepairLine = fn(&str, &dyn Fn(usize) -> Position, Site<'_>) -> Option<StateForm>;

pub(crate) fn read(section: &Section, repair: RepairLine) -> Vec<ReadLine<'_>> {
    let lines: Vec<_> = section
        .lines
        .iter()
        .filter(|line| !line.is_blank())
        .collect();
    let mut continued = vec![false; lines.len()];
    let mut result = Vec::new();
    for (index, &line) in lines.iter().enumerate() {
        if continued[index] {
            continue;
        }
        let text = grammar::state_text(line);
        let at = |offset| line.position(offset);
        let forms = Forms::parse(text, &at);
        if can_wrap(forms.as_ref())
            && let Some(joined) = Wrap::join(&lines, index)
        {
            if let Some((field, count, text)) = joined.longest() {
                joined.mark(count, &mut continued);
                result.push(ReadLine {
                    line,
                    text: text.to_owned().into(),
                    reading: StateForm::Parsed(classification(field)),
                });
                continue;
            }
            if forms.is_none()
                && let Some(reading) = repair(
                    &joined.text,
                    &|offset| joined.position(offset),
                    Site::Wrap(text),
                )
            {
                joined.mark(joined.parts.len(), &mut continued);
                result.push(ReadLine {
                    line,
                    text: joined.text.into(),
                    reading,
                });
                continue;
            }
        }
        let reading = forms
            .map(StateForm::Parsed)
            .or_else(|| repair(text, &at, Site::Line(line.depth)))
            .unwrap_or(StateForm::Unread {
                readings: Vec::new(),
                opens: false,
            });
        result.push(ReadLine {
            line,
            text: text.into(),
            reading,
        });
    }
    result
}

pub(crate) fn classification(field: Field) -> Forms {
    Forms {
        top: None,
        member: Some(Member::Field(field)),
    }
}

fn can_wrap(forms: Option<&Forms>) -> bool {
    forms.is_none_or(|forms| {
        !matches!(
            forms.top,
            Some(TopLevel::Rule(_) | TopLevel::Declaration(_))
        ) && matches!(
            forms.member,
            None | Some(Member::Field(Field {
                kind: FieldKind::Classification { .. },
                ..
            }))
        )
    })
}

struct Wrap<'a> {
    lines: &'a [&'a Line],
    parts: Vec<(usize, usize)>,
    pub text: String,
}

impl<'a> Wrap<'a> {
    pub fn join(lines: &'a [&'a Line], start: usize) -> Option<Self> {
        let head = lines[start];
        let mut joined = Self {
            lines,
            parts: vec![(0, start)],
            text: head.parsed_text().into(),
        };
        let mut previous_depth = None;
        for (index, line) in lines.iter().enumerate().skip(start + 1) {
            if line.depth <= head.depth
                || grammar::member_line(grammar::state_text(line), &|offset| line.position(offset))
                    .is_some()
            {
                break;
            }
            if previous_depth.is_some_and(|depth| line.depth > depth) {
                // Lines inside a continuation are not part of the classification.
                continue;
            }
            previous_depth = Some(line.depth);
            joined.text.push(' ');
            joined.parts.push((joined.text.len(), index));
            joined.text.push_str(line.parsed_text());
        }
        (joined.parts.len() > 1).then_some(joined)
    }

    pub fn position(&self, offset: usize) -> Position {
        let part = self.parts.partition_point(|&(start, _)| start <= offset) - 1;
        let (start, index) = self.parts[part];
        self.lines[index].position(offset - start)
    }

    pub fn longest(&self) -> Option<(Field, usize, &str)> {
        (2..=self.parts.len()).rev().find_map(|count| {
            let end = self
                .parts
                .get(count)
                .map_or(self.text.len(), |&(start, _)| start - 1);
            let text = &self.text[..end];
            grammar::wrapped_classification(text, &|offset| self.position(offset))
                .map(|field| (field, count, text))
        })
    }

    pub fn mark(&self, count: usize, continued: &mut [bool]) {
        for &(_, index) in &self.parts[1..count] {
            continued[index] = true;
        }
    }
}
