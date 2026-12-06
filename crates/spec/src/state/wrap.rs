//! Groups classification continuations before choosing the state structure.

use crate::errors::Position;
use crate::layout::Line;
use crate::written::{Field, FieldKind, Member, TopLevel};
use crate::{grammar, hints};

use super::{Forms, Parsed, StateLine};

pub(super) fn read<'a>(lines: &[&'a Line]) -> Vec<StateLine<'a>> {
    let mut state = Vec::new();
    let mut continued = vec![false; lines.len()];
    for (index, &line) in lines.iter().enumerate() {
        if continued[index] {
            continue;
        }
        let text = grammar::state_text(line);
        let at = |offset| line.position(offset);
        let single = Forms::parse(text, &at);
        if can_wrap(single.as_ref())
            && let Some((text, parsed)) = wrap(lines, index, single.is_none(), &mut continued)
        {
            state.push(StateLine { line, text, parsed });
        } else {
            let parsed = single.map_or_else(
                || Parsed::repair(text, &at, line.depth),
                |forms| Parsed::Recognized(Box::new(forms), None),
            );
            state.push(StateLine {
                line,
                text: text.into(),
                parsed,
            });
        }
    }
    state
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

fn classification(field: Field) -> Forms {
    Forms {
        top: None,
        member: Some(Member::Field(field)),
    }
}

fn wrap(
    lines: &[&Line],
    start: usize,
    incomplete: bool,
    continued: &mut [bool],
) -> Option<(String, Parsed)> {
    let head = lines[start];
    let mut joined = head.parsed_text().to_owned();
    let mut parts = vec![(0, start)];
    let mut previous_depth = None;
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        if line.depth <= head.depth {
            break;
        }
        if grammar::member_line(grammar::state_text(line), &|offset| line.position(offset))
            .is_some()
        {
            // A line that is already a member cannot be part of a wrap.
            break;
        }
        if previous_depth.is_some_and(|depth| line.depth > depth) {
            // Leave the lines under a continuation for the state reader.
            continue;
        }
        previous_depth = Some(line.depth);
        joined.push(' ');
        parts.push((joined.len(), index));
        joined.push_str(line.parsed_text());
    }
    if parts.len() == 1 {
        return None;
    }
    let at = |offset| -> Position {
        let part = parts.partition_point(|&(start, _)| start <= offset) - 1;
        let (start, index) = parts[part];
        lines[index].position(offset - start)
    };
    for count in (2..=parts.len()).rev() {
        let end = parts
            .get(count)
            .map_or(joined.len(), |&(start, _)| start - 1);
        if let Some(field) = grammar::wrapped_classification(&joined[..end], &at) {
            mark(&parts[..count], continued);
            return Some((
                joined[..end].into(),
                Parsed::Recognized(Box::new(classification(field)), None),
            ));
        }
    }
    if incomplete {
        let parsed = match hints::repair(&joined, &at, grammar::wrapped_classification) {
            Ok(repair) => Parsed::Recognized(
                Box::new(classification(repair.reading)),
                Some((repair.edited_at, repair.hint)),
            ),
            Err(readings)
                if !readings.is_empty()
                    || head.parsed_text().ends_with(" is")
                    || head.parsed_text().ends_with(',') =>
            {
                Parsed::Unrecognized(readings.into_iter().map(classification).collect())
            }
            Err(_) => return None,
        };
        mark(&parts, continued);
        Some((joined, parsed))
    } else {
        None
    }
}

fn mark(parts: &[(usize, usize)], continued: &mut [bool]) {
    for &(_, index) in &parts[1..] {
        continued[index] = true;
    }
}
