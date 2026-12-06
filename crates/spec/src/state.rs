//! Reads the state section and the blocks under declarations and set fields.

use crate::errors::{self, Diagnostic, Hint, Kind};
use crate::grammar;
use crate::layout::Line;
use crate::written::{Collection, Field, FieldKind, Member, Text, TopLevel};

struct Node<'a> {
    line: &'a Line,
    children: Vec<Node<'a>>,
}

pub fn read(lines: &[Line], diagnostics: &mut Vec<Diagnostic>) -> Vec<TopLevel> {
    let mut lines = lines.iter().filter(|line| !line.is_blank()).peekable();
    nodes_at(&mut lines, 0)
        .iter()
        .map(|node| {
            let mut top = match grammar::top_line(node.line) {
                Ok(top) => top,
                Err(error) => {
                    if error.kind == Kind::UnrecognizedLine
                        && wrapped_classification(node, diagnostics).is_some()
                    {
                        diagnostics.push(errors::unrecognized_line(
                            error.at,
                            true,
                            Some(Hint::ClassificationOutsideSet),
                        ));
                        return TopLevel::Unrecognized(text(node.line));
                    }
                    return TopLevel::Unrecognized(unrecognized(node, error, diagnostics));
                }
            };
            match &mut top {
                TopLevel::Declaration(declaration) => {
                    declaration.members = block(node, declaration.with, diagnostics);
                }
                TopLevel::Containment(_) | TopLevel::Rule(_) => no_block(node, diagnostics),
                TopLevel::Unrecognized(_) => {}
            }
            top
        })
        .collect()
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

fn member(node: &Node, diagnostics: &mut Vec<Diagnostic>) -> Member {
    let mut member = match grammar::member_line(node.line) {
        Ok(member) => member,
        Err(error) => {
            if error.kind == Kind::UnrecognizedLine
                && let Some(field) = wrapped_classification(node, diagnostics)
            {
                return Member::Field(field);
            }
            return Member::Unrecognized(unrecognized(node, error, diagnostics));
        }
    };
    match &mut member {
        Member::Field(field) => match field.kind {
            FieldKind::Collection {
                collection: Collection::Set,
                ..
            } => {
                field.members = block(node, field.with, diagnostics);
            }
            FieldKind::Collection {
                collection: Collection::Seq,
                ..
            } if field.with => {
                diagnostics.push(errors::seq_field_block(field.at));
            }
            _ => no_block(node, diagnostics),
        },
        Member::Unique(_) | Member::Rule(_) => no_block(node, diagnostics),
        Member::Unrecognized(_) => {}
    }
    member
}

fn unrecognized(node: &Node, error: Diagnostic, diagnostics: &mut Vec<Diagnostic>) -> Text {
    diagnostics.push(error);
    for child in &node.children {
        member(child, diagnostics);
    }
    text(node.line)
}

fn text(line: &Line) -> Text {
    Text {
        text: line.parsed_text().into(),
        at: line.position(0),
    }
}

/// Read blocks even when `with` is missing so that independent mistakes are reported.
fn block(node: &Node, with: bool, diagnostics: &mut Vec<Diagnostic>) -> Vec<Member> {
    let at = node.line.position(0);
    if with && node.children.is_empty() {
        diagnostics.push(errors::empty_with(at));
    }
    if !with && !node.children.is_empty() {
        diagnostics.push(errors::missing_with(at));
    }
    node.children
        .iter()
        .map(|child| member(child, diagnostics))
        .collect()
}

fn no_block(node: &Node, diagnostics: &mut Vec<Diagnostic>) {
    if let Some(child) = node.children.first() {
        diagnostics.push(errors::unexpected_indent(child.line.position(0)));
    }
}

fn wrapped_classification(node: &Node, diagnostics: &mut Vec<Diagnostic>) -> Option<Field> {
    let first = node.line.parsed_text();
    if node.children.is_empty() || !(first.ends_with(" is") || first.ends_with(',')) {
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
    match grammar::wrapped_classification(&text, at) {
        Ok(field) => {
            for child in &node.children {
                no_block(child, diagnostics);
            }
            Some(field)
        }
        Err(error) => {
            if error.kind == Kind::Internal {
                diagnostics.push(error);
            }
            None
        }
    }
}
