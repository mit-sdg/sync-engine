//! Reads the state section and the blocks under declarations and set fields.

use crate::errors::{self, Diagnostic, Hint, Kind};
use crate::grammar;
use crate::layout::{Line, Section};
use crate::written::{Collection, Field, FieldKind, Member, Text, TopLevel};

struct Node<'a> {
    line: &'a Line,
    children: Vec<Node<'a>>,
}

pub fn read<'a>(
    sections: impl Iterator<Item = &'a Section>,
    unrecognized: &mut Vec<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<TopLevel> {
    let mut reader = Reader {
        diagnostics,
        unrecognized,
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
    // Syntax-only blocks can contain failed names even when their members are dropped.
    unrecognized: &'a mut Vec<String>,
}

impl Reader<'_> {
    fn top(&mut self, node: &Node) -> TopLevel {
        let mut top = match grammar::top_line(node.line) {
            Ok(top) => top,
            Err(error) => {
                let text = match self.wrapped(node, &error) {
                    Some((text, field)) => {
                        let error = if field.is_some() {
                            errors::unrecognized_line(
                                error.at,
                                true,
                                Some(Hint::ClassificationOutsideSet),
                            )
                        } else {
                            error
                        };
                        self.reject(text, error)
                    }
                    None => self.unrecognized(node, error),
                };
                return TopLevel::Unrecognized(text);
            }
        };
        match &mut top {
            TopLevel::Declaration(declaration) => {
                declaration.members = self.block(node, declaration.with);
            }
            TopLevel::Containment(_) => {
                self.no_block(node);
                self.members(node);
            }
            TopLevel::Rule(_) => self.no_block(node),
            TopLevel::Unrecognized(_) => {}
        }
        top
    }

    fn member(&mut self, node: &Node, members: &mut Vec<Member>) {
        match grammar::member_line(node.line) {
            Ok(Member::Field(mut field)) => match field.kind {
                FieldKind::Collection {
                    collection: Collection::Set,
                    ..
                } => {
                    field.members = self.block(node, field.with);
                    members.push(Member::Field(field));
                }
                FieldKind::Collection {
                    collection: Collection::Seq,
                    ..
                } if field.with => {
                    self.diagnostics.push(errors::seq_field_block(field.at));
                    self.no_block(node);
                    self.members(node);
                    members.push(Member::Field(field));
                }
                _ => {
                    members.push(Member::Field(field));
                    self.recover_members(node, members);
                }
            },
            Ok(member @ Member::Unique(_)) => {
                members.push(member);
                self.recover_members(node, members);
            }
            Ok(member) => {
                self.no_block(node);
                members.push(member);
            }
            Err(error) => {
                let member = match self.wrapped(node, &error) {
                    Some((_, Some(field))) => Member::Field(field),
                    Some((text, None)) => Member::Unrecognized(self.reject(text, error)),
                    None => Member::Unrecognized(self.unrecognized(node, error)),
                };
                members.push(member);
            }
        }
    }

    fn unrecognized(&mut self, node: &Node, error: Diagnostic) -> Text {
        let text = self.reject(node.line.parsed_text().into(), error);
        self.no_block(node);
        self.members(node);
        text
    }

    fn reject(&mut self, text: String, error: Diagnostic) -> Text {
        let at = error.at;
        self.diagnostics.push(error);
        self.unrecognized.push(text.clone());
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
        self.append_members(node, &mut members);
        members
    }

    fn recover_members(&mut self, node: &Node, members: &mut Vec<Member>) {
        self.no_block(node);
        self.append_members(node, members);
    }

    fn append_members(&mut self, node: &Node, members: &mut Vec<Member>) {
        for child in &node.children {
            self.member(child, members);
        }
    }

    fn no_block(&mut self, node: &Node) {
        if let Some(child) = node.children.first() {
            self.diagnostics
                .push(errors::unexpected_indent(child.line.position(0)));
        }
    }

    fn wrapped(&mut self, node: &Node, error: &Diagnostic) -> Option<(String, Option<Field>)> {
        let first = node.line.parsed_text();
        if error.kind != Kind::UnrecognizedLine
            || node.children.is_empty()
            || !(first.ends_with(" is") || first.ends_with(','))
        {
            return None;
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
        let field = match grammar::wrapped_classification(&text, at) {
            Ok(field) => {
                for child in &node.children {
                    self.no_block(child);
                }
                Some(field)
            }
            Err(error) => {
                if error.kind == Kind::Internal {
                    self.diagnostics.push(error);
                }
                None
            }
        };
        Some((text, field))
    }
}
