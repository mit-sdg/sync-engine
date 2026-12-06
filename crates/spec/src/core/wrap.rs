//! Reads a classification with its indented continuation lines.

use crate::{
    Position,
    problem::Edit,
    recover,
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
    pub misaligned: Vec<&'a Line>,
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

pub(crate) fn read(section: &Section) -> Vec<ReadLine<'_>> {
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
            && let Some((reading, count)) = joined.read(text, forms.is_some())
        {
            result.push(ReadLine {
                line,
                text: joined.prefix(count).to_owned().into(),
                reading,
                misaligned: joined.consume(count, &mut continued),
            });
            continue;
        }
        // A bare singleton opener at member depth with no block also reads
        // as a value field with a stray `with`.
        let stray_with = line.depth > 1
            && forms.as_ref().is_some_and(|forms| {
                forms.member.is_none()
                    && matches!(&forms.top, Some(TopLevel::Declaration(d)) if d.is_singleton() && d.with)
            })
            && lines.get(index + 1).is_none_or(|next| next.depth <= line.depth)
            && lines[..index].iter().rev().find(|parent| parent.depth < line.depth)
                .is_some_and(|parent| parent.parsed_text().ends_with(" with"));
        let reading = forms
            .filter(|_| !stray_with)
            .map(StateForm::Parsed)
            .or_else(|| recover::line::state(text, &at, Site::Line(line.depth)))
            .unwrap_or(StateForm::Unread {
                readings: Vec::new(),
                opens: false,
            });
        result.push(ReadLine {
            line,
            text: text.into(),
            reading,
            misaligned: Vec::new(),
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
        matches!(
            forms.member,
            Some(Member::Field(Field {
                kind: FieldKind::Value { .. } | FieldKind::Classification { .. },
                ..
            }))
        )
    })
}

struct Wrap<'lines, 'a> {
    lines: &'lines [&'a Line],
    parts: Vec<(usize, usize)>,
    pub text: String,
}

impl<'lines, 'a> Wrap<'lines, 'a> {
    pub fn join(lines: &'lines [&'a Line], start: usize) -> Option<Self> {
        let head = lines[start];
        let mut joined = Self {
            lines,
            parts: vec![(0, start)],
            text: head.parsed_text().into(),
        };
        let mut previous_depth = None;
        for (index, line) in lines.iter().enumerate().skip(start + 1) {
            if line.depth < head.depth
                || (line.depth == head.depth && previous_depth.is_some())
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

    fn prefix(&self, count: usize) -> &str {
        let end = self
            .parts
            .get(count)
            .map_or(self.text.len(), |&(start, _)| start - 1);
        &self.text[..end]
    }

    fn read(&self, head: &str, parsed_head: bool) -> Option<(StateForm, usize)> {
        let at = |offset| self.position(offset);
        let counts = (2..=self.parts.len()).rev();
        let parsed = counts.clone().find_map(|count| {
            grammar::wrapped_classification(self.prefix(count), &at)
                .map(|field| (StateForm::Parsed(classification(field)), count))
        });
        // The grammar may confirm an aligned continuation, but a repair
        // must not absorb a separate damaged line at the same depth.
        if self.lines[self.parts[0].1].depth == self.lines[self.parts[1].1].depth {
            return parsed;
        }
        let shorter = parsed.as_ref().map_or(1, |(_, count)| *count);
        let mut unread = None;
        for count in counts.take_while(|&count| count > shorter) {
            match recover::line::state(self.prefix(count), &at, Site::Wrap(head)) {
                Some(reading @ StateForm::Edited(..)) => return Some((reading, count)),
                Some(reading) if parsed.is_none() && !parsed_head => {
                    unread.get_or_insert((reading, count));
                }
                _ => {}
            }
        }
        parsed.or(unread)
    }

    fn consume(&self, count: usize, continued: &mut [bool]) -> Vec<&'a Line> {
        let expected = self.lines[self.parts[0].1].depth + 1;
        let mut misaligned = Vec::new();
        for &(_, index) in &self.parts[1..count] {
            let line = self.lines[index];
            if line.depth != expected && !line.bad_indent {
                misaligned.push(line);
            }
            continued[index] = true;
        }
        misaligned
    }
}
