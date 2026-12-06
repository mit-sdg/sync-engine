//! Reads the state section and the blocks under declarations and set fields.

use crate::errors::{self, Diagnostic, Kind};
use crate::grammar;
use crate::layout::Line;
use crate::written::{Collection, Field, FieldKind, Member, TopLevel};

struct Node<'a> {
    line: &'a Line,
    children: Vec<Node<'a>>,
}

pub fn read(lines: &[Line], diagnostics: &mut Vec<Diagnostic>) -> Vec<TopLevel> {
    let mut lines = lines.iter().filter(|line| !line.is_blank()).peekable();
    nodes_at(&mut lines, 0)
        .iter()
        .filter_map(|node| {
            let mut top = report(grammar::top_line(node.line), diagnostics)?;
            match &mut top {
                TopLevel::Declaration(declaration) => {
                    declaration.members = block(node, declaration.with, diagnostics);
                }
                TopLevel::Containment(_) | TopLevel::Rule(_) => no_block(node, diagnostics),
            }
            Some(top)
        })
        .collect()
}

/// Reads successive lines at this depth or deeper. Starting at zero lets a
/// jump on the first line leave the later, shallower declarations in the tree.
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

fn member(node: &Node, diagnostics: &mut Vec<Diagnostic>) -> Option<Member> {
    let parsed = grammar::member_line(node.line);
    let text = &node.line.text;
    if let Err(error) = &parsed
        && error.kind == Kind::UnrecognizedLine
        && !node.children.is_empty()
        && (text.ends_with(" is") || text.ends_with(','))
    {
        return wrapped_classification(node, diagnostics).map(Member::Field);
    }
    let mut member = report(parsed, diagnostics)?;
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
    }
    Some(member)
}

fn report<T>(parsed: Result<T, Diagnostic>, diagnostics: &mut Vec<Diagnostic>) -> Option<T> {
    parsed.map_err(|error| diagnostics.push(error)).ok()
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
        .filter_map(|child| member(child, diagnostics))
        .collect()
}

fn no_block(node: &Node, diagnostics: &mut Vec<Diagnostic>) {
    if let Some(child) = node.children.first() {
        diagnostics.push(errors::unexpected_indent(child.line.position(0)));
    }
}

fn wrapped_classification(node: &Node, diagnostics: &mut Vec<Diagnostic>) -> Option<Field> {
    let mut text = node.line.text.clone();
    let mut starts = vec![(0, node.line)];
    for child in &node.children {
        text.push(' ');
        starts.push((text.len(), child.line));
        text.push_str(&child.line.text);
        for nested in &child.children {
            diagnostics.push(errors::unexpected_indent(nested.line.position(0)));
        }
    }
    let at = |offset| {
        let index = starts.partition_point(|&(start, _)| start <= offset) - 1;
        let (start, line) = starts[index];
        line.position(offset - start)
    };
    report(grammar::wrapped_classification(&text, at), diagnostics)
}
