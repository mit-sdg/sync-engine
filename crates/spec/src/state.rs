//! Reads the state section: each line through the grammar, and the blocks of
//! lines indented under declarations and set fields.

use crate::errors::{self, Diagnostic};
use crate::grammar;
use crate::lines::{Line, Node};
use crate::written::{Collection, FieldKind, Member, TopLevel};

/// Reads the top-level state lines and the blocks under them.
pub fn state(nodes: &[Node], diagnostics: &mut Vec<Diagnostic>) -> Vec<TopLevel> {
    nodes
        .iter()
        .filter_map(|node| top_level(node, diagnostics))
        .collect()
}

fn top_level(node: &Node, diagnostics: &mut Vec<Diagnostic>) -> Option<TopLevel> {
    let mut top = grammar::top_line(&node.line, diagnostics)?;
    match &mut top {
        TopLevel::Declaration(declaration) => {
            declaration.members = block(node, declaration.with, diagnostics)
        }
        TopLevel::Containment(_) | TopLevel::Rule(_) => no_block(node, diagnostics),
    }
    Some(top)
}

fn member(node: &Node, diagnostics: &mut Vec<Diagnostic>) -> Option<Member> {
    if wraps(node) {
        return wrapped_classification(node, diagnostics);
    }
    let mut member = grammar::member_line(&node.line, diagnostics)?;
    match &mut member {
        Member::Field(field)
            if matches!(
                field.kind,
                FieldKind::Collection {
                    collection: Collection::Seq,
                    ..
                }
            ) && (field.with || !node.children.is_empty()) =>
        {
            // The block cannot describe sequence positions, so reading it would add misleading errors.
            diagnostics.push(errors::seq_field_block(field.at));
        }
        Member::Field(field) => field.members = block(node, field.with, diagnostics),
        Member::Classification(_) | Member::Unique(_) | Member::Rule(_) => {
            no_block(node, diagnostics)
        }
    }
    Some(member)
}

/// The lines under a declaration or set field. They are read even when `with`
/// is missing, so that their own mistakes are reported too.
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

/// A classification can wrap after `is` or after a comma. Its continuation
/// lines are indented under it, since a classification has no block of its
/// own.
fn wraps(node: &Node) -> bool {
    let text = &node.line.text;
    !node.children.is_empty() && (text.ends_with(" is") || text.ends_with(','))
}

fn wrapped_classification(node: &Node, diagnostics: &mut Vec<Diagnostic>) -> Option<Member> {
    let mut text = node.line.text.clone();
    for child in &node.children {
        text.push(' ');
        text.push_str(&child.line.text);
    }
    let line = Line {
        text,
        ..node.line.clone()
    };
    match grammar::member_line(&line, diagnostics)? {
        classification @ Member::Classification(_) => Some(classification),
        _ => {
            diagnostics.push(errors::unrecognized_line(line.position(0), false, None));
            None
        }
    }
}
