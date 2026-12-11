use source::{Indentation, IndentationProblem, Line as PhysicalLine, Strings};

use crate::{
    Diagnostic, Kind, Position,
    grammar::{self, Rule},
    messages,
};

// Bound recursion in the grammar and in the written tree.
pub(super) const MAX_NESTING: usize = 48;

pub(super) struct Line<'a> {
    pub text: String,
    pub depth: usize,
    pub handler: bool,
    pub too_deep: bool,
    bad_indent: bool,
    fragments: Vec<(usize, PhysicalLine<'a>)>,
}

impl Line<'_> {
    pub fn position(&self, offset: usize) -> Position {
        let fragment = self
            .fragments
            .partition_point(|&(start, _)| start <= offset);
        let Some(&(start, line)) = self.fragments.get(fragment.saturating_sub(1)) else {
            return Position { line: 1, column: 1 };
        };
        line.position(offset - start)
    }
}

impl<'a> Line<'a> {
    fn append(&mut self, line: PhysicalLine<'a>, text: &str) {
        self.text.push(' ');
        self.fragments.push((self.text.len(), line));
        self.text.push_str(text);
    }
}

pub(super) fn read<'a>(input: &'a str, diagnostics: &mut Vec<Diagnostic>) -> Vec<Line<'a>> {
    let mut lines: Vec<Line<'a>> = Vec::new();
    let mut brackets = Brackets::default();
    let mut indentation = Indentation::default();
    for physical in source::lines(input) {
        let text = source::without_comment(physical.text, Strings::DoubleQuoted);
        if text.is_empty() {
            continue;
        }

        if !physical.is_indented()
            && !brackets.open.is_empty()
            && grammar::starts(text, Rule::declaration_start)
        {
            brackets.open.clear();
        }

        let suffix = grammar::continuation(text);
        if let Some(line) = lines.last_mut()
            && !brackets.unclosed_text
            && (!brackets.open.is_empty() || suffix_joins(suffix, line))
        {
            line.append(physical, text);
        } else {
            let handler = suffix == Some(Rule::handler_suffix);
            let indent = if handler {
                source::Indent::default()
            } else {
                indentation.measure(physical, || None)
            };
            if let Some(problem) = indent.problem {
                diagnostics.push(messages::indentation(physical.position(0), problem));
            }
            lines.push(Line {
                text: text.to_owned(),
                depth: indent.depth,
                handler,
                too_deep: false,
                bad_indent: indent.problem.is_some(),
                fragments: vec![(0, physical)],
            });
        }
        if let Some(at) = brackets.scan(physical, text)
            && let Some(line) = lines.last_mut()
            && !line.too_deep
        {
            line.too_deep = true;
            diagnostics.push(messages::error(Kind::Nesting, at));
        }
    }
    lines
}

fn suffix_joins(suffix: Option<Rule>, previous: &Line<'_>) -> bool {
    match suffix {
        Some(Rule::otherwise_suffix | Rule::boolean_suffix) => true,
        Some(Rule::address_suffix) => {
            previous.depth == 0
                && !previous.handler
                && grammar::starts(&previous.text, Rule::request_start)
        }
        Some(Rule::output_suffix) => {
            previous.depth == 0
                && !previous.handler
                && grammar::starts(&previous.text, Rule::result_header)
        }
        _ => false,
    }
}

#[derive(Default)]
struct Brackets {
    open: Vec<u8>,
    unclosed_text: bool,
}

impl Brackets {
    fn scan(&mut self, line: PhysicalLine<'_>, text: &str) -> Option<Position> {
        let mut quoted = false;
        let mut too_deep = None;
        let mut bytes = text.bytes().enumerate();
        while let Some((offset, byte)) = bytes.next() {
            match byte {
                b'"' => quoted = !quoted,
                b'\\' if quoted => {
                    bytes.next();
                }
                _ if quoted => {}
                b'(' | b'[' => {
                    self.open.push(if byte == b'(' { b')' } else { b']' });
                    if self.open.len() == MAX_NESTING + 1 {
                        too_deep = too_deep.or_else(|| Some(line.position(offset)));
                    }
                }
                b')' | b']' if self.open.pop() != Some(byte) => self.open.clear(),
                _ => {}
            }
        }
        self.unclosed_text = quoted;
        if quoted {
            self.open.clear();
        }
        too_deep
    }
}

pub(super) fn depth_problem(line: &Line<'_>, expected: usize) -> Option<Diagnostic> {
    if line.bad_indent {
        return None;
    }
    let problem = IndentationProblem::between(line.depth, expected)?;
    Some(messages::indentation(line.position(0), problem))
}
