//! Reads the state section and the blocks under declarations and set fields.

use crate::errors::{self, Diagnostic, Hint, Position};
use crate::layout::{Line, Section};
use crate::written::{Collection, Field, FieldKind, Member, Text, TopLevel, Unrecognized};
use crate::{grammar, hints};

struct Node<'a> {
    line: &'a Line,
    children: Vec<Node<'a>>,
}

impl Node<'_> {
    fn record_lines(&self, lines: &mut Vec<String>) {
        lines.push(self.line.parsed_text().into());
        for child in &self.children {
            child.record_lines(lines);
        }
    }

    fn starts_wrap(&self) -> bool {
        let text = self.line.parsed_text();
        text.ends_with(" is") || text.ends_with(',')
    }
}

struct Wrap<'a> {
    text: String,
    starts: Vec<(usize, &'a Line)>,
}

impl<'a> Wrap<'a> {
    fn new(node: &Node<'a>) -> Option<Self> {
        if node.children.is_empty() {
            return None;
        }
        let mut text = node.line.parsed_text().to_owned();
        let mut starts = vec![(0, node.line)];
        for child in &node.children {
            text.push(' ');
            starts.push((text.len(), child.line));
            text.push_str(child.line.parsed_text());
        }
        Some(Self { text, starts })
    }

    fn position(&self, offset: usize) -> Position {
        let index = self.starts.partition_point(|&(start, _)| start <= offset) - 1;
        let (start, line) = self.starts[index];
        line.position(offset - start)
    }
}

pub fn read<'a>(
    sections: impl Iterator<Item = &'a Section>,
    unrecognized: &mut Vec<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<TopLevel> {
    let mut reader = Reader {
        diagnostics,
        unrecognized: Some(unrecognized),
    };
    let mut state = Vec::new();
    for section in sections {
        let mut lines = section
            .lines
            .iter()
            .filter(|line| !line.is_blank())
            .peekable();
        state.extend(nodes_at(&mut lines, 0).iter().map(|node| reader.top(node)));
    }
    state
}

/// Reads successive lines at this depth or deeper.
fn nodes_at<'a>(
    lines: &mut std::iter::Peekable<impl Iterator<Item = &'a Line>>,
    depth: usize,
) -> Vec<Node<'a>> {
    let mut nodes = Vec::new();
    while let Some(line) = lines.next_if(|line| line.depth >= depth) {
        let children = nodes_at(lines, line.depth + 1);
        nodes.push(Node { line, children });
    }
    nodes
}

struct Reader<'a> {
    diagnostics: &'a mut Vec<Diagnostic>,
    unrecognized: Option<&'a mut Vec<String>>,
}

impl Reader<'_> {
    fn top(&mut self, node: &Node) -> TopLevel {
        let at = |offset| node.line.position(offset);
        let mut top = grammar::top_line(grammar::state_text(node.line), &at)
            .unwrap_or_else(|| self.recover_top(node));
        match &mut top {
            TopLevel::Declaration(declaration) => {
                declaration.members = self.block(node, declaration.with);
            }
            TopLevel::Containment(_) => {
                self.stray(node);
                self.members(node);
            }
            TopLevel::Rule(_) => self.stray(node),
            TopLevel::Unrecognized(_) => {}
        }
        top
    }

    fn member(&mut self, node: &Node, members: &mut Vec<Member>) {
        let at = |offset| node.line.position(offset);
        let mut member = match grammar::member_line(grammar::state_text(node.line), &at) {
            Some(member) => member,
            None => match self.recover_wrap(node) {
                Some(member) => {
                    members.push(member);
                    return;
                }
                None => self
                    .repair_line(node, false, grammar::member_line)
                    .unwrap_or_else(Member::Unrecognized),
            },
        };
        match &mut member {
            Member::Field(Field {
                kind: FieldKind::Collection { collection, .. },
                with,
                members: block,
                at,
                ..
            }) => match collection {
                Collection::Set => *block = self.block(node, *with),
                Collection::Seq => {
                    if *with {
                        self.diagnostics.push(errors::seq_field_block(*at));
                    } else {
                        self.stray(node);
                    }
                    self.members(node);
                }
            },
            Member::Field(_) | Member::Unique(_) => {
                members.push(member);
                self.stray(node);
                members.extend(self.members(node));
                return;
            }
            Member::Rule(_) => self.stray(node),
            Member::Unrecognized(_) => {}
        }
        members.push(member);
    }

    fn reject<T>(
        &mut self,
        node: &Node,
        text: &str,
        top_level: bool,
        hint: Option<Hint>,
        readings: Vec<T>,
    ) -> Unrecognized<T> {
        let at = node.line.position(0);
        let hint = hint.or_else(|| hints::for_line(text, top_level));
        self.diagnostics
            .push(errors::unrecognized_line(at, top_level, hint));
        if let Some(lines) = &mut self.unrecognized {
            node.record_lines(lines);
        }
        Unrecognized {
            text: Text {
                text: text.into(),
                at,
            },
            readings,
        }
    }

    /// Read blocks even when `with` is missing so that independent mistakes are reported.
    fn block(&mut self, node: &Node, with: bool) -> Vec<Member> {
        let at = node.line.position(0);
        if with && node.children.is_empty() {
            self.diagnostics.push(errors::empty_with(at));
        }
        if !with && !node.children.is_empty() {
            self.diagnostics.push(errors::missing_with(at));
        }
        self.members(node)
    }

    fn members(&mut self, node: &Node) -> Vec<Member> {
        let mut members = Vec::new();
        for child in &node.children {
            self.member(child, &mut members);
        }
        members
    }

    fn stray(&mut self, node: &Node) {
        if let Some(child) = node.children.first()
            && !child.line.bad_indent
        {
            self.diagnostics
                .push(errors::unexpected_indent(child.line.position(0)));
        }
    }

    fn finish_wrap(&mut self, node: &Node) {
        for child in &node.children {
            self.stray(child);
        }
    }

    fn recover_top(&mut self, node: &Node) -> TopLevel {
        if let Some(wrap) = Wrap::new(node) {
            let classification =
                grammar::wrapped_classification(&wrap.text, &|offset| wrap.position(offset))
                    .is_some();
            if classification {
                self.finish_wrap(node);
            }
            if classification || node.starts_wrap() {
                let hint = classification.then_some(Hint::ClassificationOutsideSet);
                return TopLevel::Unrecognized(self.reject(
                    node,
                    &wrap.text,
                    true,
                    hint,
                    Vec::new(),
                ));
            }
        }
        self.repair_line(node, true, grammar::top_line)
            .unwrap_or_else(TopLevel::Unrecognized)
    }

    fn recover_wrap(&mut self, node: &Node) -> Option<Member> {
        let wrap = Wrap::new(node)?;
        let at = |offset| wrap.position(offset);
        if let Some(field) = grammar::wrapped_classification(&wrap.text, &at) {
            self.finish_wrap(node);
            return Some(Member::Field(field));
        }
        match hints::repair(&wrap.text, &at, grammar::wrapped_classification) {
            Ok((field, hint)) => {
                self.diagnostics
                    .push(errors::unrecognized_line(at(0), false, Some(hint)));
                self.finish_wrap(node);
                Some(Member::Field(field))
            }
            Err(readings) if node.starts_wrap() || !readings.is_empty() => {
                let readings = readings.into_iter().map(Member::Field).collect();
                Some(Member::Unrecognized(
                    self.reject(node, &wrap.text, false, None, readings),
                ))
            }
            Err(_) => None,
        }
    }

    fn repair_line<T: Eq>(
        &mut self,
        node: &Node,
        top_level: bool,
        parse: impl Fn(&str, &dyn Fn(usize) -> Position) -> Option<T>,
    ) -> Result<T, Unrecognized<T>> {
        let text = grammar::state_text(node.line);
        let at = |offset| node.line.position(offset);
        match hints::repair(text, &at, parse) {
            Ok((reading, hint)) => {
                self.diagnostics
                    .push(errors::unrecognized_line(at(0), top_level, Some(hint)));
                Ok(reading)
            }
            Err(readings) => {
                let rejected =
                    self.reject(node, node.line.parsed_text(), top_level, None, readings);
                // The entire block already supplies rejected names.
                Reader {
                    diagnostics: self.diagnostics,
                    unrecognized: None,
                }
                .members(node);
                Err(rejected)
            }
        }
    }
}
