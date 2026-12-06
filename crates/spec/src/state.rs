//! Reads the state section and the blocks under declarations and set fields.

use crate::errors::{self, Diagnostic, Hint};
use crate::grammar;
use crate::layout::{Line, Section};
use crate::written::{Collection, Field, FieldKind, Member, Text, TopLevel};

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
        let mut top = match grammar::top_line(node.line) {
            Ok(top) => top,
            Err(error) => {
                let at = error.at;
                let text = match self.recover(node, error) {
                    Ok((text, _)) => self.reject(
                        node,
                        text,
                        errors::unrecognized_line(at, true, Some(Hint::ClassificationOutsideSet)),
                    ),
                    Err(text) => text,
                };
                return TopLevel::Unrecognized(text);
            }
        };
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
        let mut member = match grammar::member_line(node.line) {
            Ok(member) => member,
            Err(error) => {
                members.push(match self.recover(node, error) {
                    Ok((_, field)) => Member::Field(field),
                    Err(text) => Member::Unrecognized(text),
                });
                return;
            }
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

    fn reject(&mut self, node: &Node, text: String, error: Diagnostic) -> Text {
        let at = error.at;
        self.diagnostics.push(error);
        if let Some(lines) = &mut self.unrecognized {
            node.record_lines(lines);
        }
        Text { text, at }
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

    fn recover(&mut self, node: &Node, error: Diagnostic) -> Result<(String, Field), Text> {
        let first = node.line.parsed_text();
        if node.children.is_empty() {
            return Err(self.reject(node, first.into(), error));
        }
        let mut text = first.to_string();
        let mut starts = vec![(0, node.line)];
        for child in &node.children {
            text.push(' ');
            starts.push((text.len(), child.line));
            text.push_str(child.line.parsed_text());
        }
        let at = |offset| {
            let index = starts.partition_point(|&(start, _)| start <= offset) - 1;
            let (start, line) = starts[index];
            line.position(offset - start)
        };
        if let Ok(field) = grammar::wrapped_classification(&text, at) {
            for child in &node.children {
                self.stray(child);
            }
            Ok((text, field))
        } else if first.ends_with(" is") || first.ends_with(',') {
            Err(self.reject(node, text, error))
        } else {
            let rejected = self.reject(node, first.into(), error);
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
