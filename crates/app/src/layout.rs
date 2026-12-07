//! Reads the header and the concepts section.

use source::{IndentUnit, Indentation, IndentationProblem, Line, Strings, without_comment};

use crate::grammar;
use crate::messages::Problem::*;
use crate::written::App;
use crate::{Diagnostic, Position};

pub(crate) fn read(text: &str, diagnostics: &mut Vec<Diagnostic>) -> App {
    let mut lines = source::lines(text)
        .filter_map(|line| {
            let text = without_comment(line.text, Strings::None);
            (!text.is_empty()).then_some((line, text))
        })
        .peekable();
    let start = lines
        .peek()
        .map_or(Position { line: 1, column: 1 }, |(line, _)| margin(*line));
    let name = match lines.next_if(|(_, text)| !grammar::is_section(text)) {
        Some((line, text)) => {
            if line.is_indented() {
                diagnostics.push(IndentedFirstLine.at(margin(line)));
            }
            grammar::header(line, text)
                .map_err(|at| diagnostics.push(MalformedHeader.at(at)))
                .ok()
        }
        None => {
            diagnostics.push(MissingHeader.at(start));
            None
        }
    };

    if lines
        .peek()
        .is_none_or(|(_, text)| !grammar::is_section(text))
    {
        let at = lines.peek().map_or(start, |(line, _)| line.position(0));
        diagnostics.push(MissingSection.at(at));
    }
    let mut indentation = Indentation::default();
    let mut seen_section = false;
    let mut instances = Vec::new();
    while let Some((line, text)) = lines.next() {
        if grammar::is_section(text) {
            if seen_section {
                diagnostics.push(DuplicateSection.at(line.position(0)));
            } else if line.is_indented() {
                diagnostics.push(IndentedSection.at(margin(line)));
            }
            seen_section = true;
            continue;
        }

        let indent =
            indentation.measure(line, || IndentUnit::from_spaces(lines.peek()?.0.spaces()?));
        if let Some(problem) = indent
            .problem
            .or_else(|| IndentationProblem::between(indent.depth, 1))
        {
            diagnostics.push(BadIndentation(problem).at(margin(line)));
        }
        match grammar::instance(line, text) {
            Ok(instance) => instances.push(instance),
            Err(at) => {
                diagnostics.push(MalformedInstance.at(at));
                instances.extend(grammar::recover_instance(line, text));
            }
        }
    }
    App { name, instances }
}

fn margin(line: Line<'_>) -> Position {
    Position {
        line: line.number,
        column: 1,
    }
}
