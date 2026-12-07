use source::IndentationProblem;

use crate::{Diagnostic, Position, Severity};

/// A stable kind of syntax diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Indentation,
    Nesting,
    Declaration,
    ReactionSection,
    SectionOrder,
    MissingTrigger,
    Trigger,
    MissingThen,
    MissingBody,
    UnexpectedBody,
    Fact,
    ViewLine,
    ViewTail,
    RepeatedViewClause,
    CodeViewType,
    Step,
    ElseWithoutIf,
    Handler,
    HandlerWithoutStep,
}

pub(super) fn error(kind: Kind, at: Position) -> Diagnostic {
    let (message, hint) = match kind {
        Kind::Indentation => ("This line has the wrong indentation.", None),
        Kind::Nesting => (
            "This composition is nested too deeply.",
            Some("Split the expression or body into smaller parts."),
        ),
        Kind::Declaration => (
            "This is not a composition declaration.",
            Some("Write a reaction, request, view, computation, or constant header."),
        ),
        Kind::ReactionSection => (
            "This is not a reaction section.",
            Some("Write `when` or `after`, an optional `where`, then `then`."),
        ),
        Kind::SectionOrder => (
            "This reaction section is repeated or out of order.",
            Some(
                "Start with `when` or `after`, follow with `where` if needed, and end with `then`.",
            ),
        ),
        Kind::MissingTrigger => (
            "This reaction has no trigger.",
            Some("Start the reaction body with `when` or `after`."),
        ),
        Kind::Trigger => (
            "This is not a reaction trigger.",
            Some(
                "Write a concept action with the parts it binds, or `when started` for startup. Join action triggers with `or`.",
            ),
        ),
        Kind::MissingThen => (
            "This reaction has no `then` section.",
            Some("Add `then` followed by its steps."),
        ),
        Kind::MissingBody => ("This line needs an indented body.", None),
        Kind::UnexpectedBody => ("This line cannot open an indented body.", None),
        Kind::Fact => (
            "This is not a fact.",
            Some("Write a naming line, an `each` line, an `include` line, or a condition."),
        ),
        Kind::ViewLine => (
            "This is not a view body line.",
            Some("Write a fact, a nested field, or a clause such as `order by`."),
        ),
        Kind::ViewTail => (
            "This line must come before the view's final clauses.",
            Some("Put `order by`, `limit`, and `offset` after every fact and nested field."),
        ),
        Kind::RepeatedViewClause => ("This clause is already written for these rows.", None),
        Kind::CodeViewType => (
            "A view written in code needs a type for this part.",
            Some("Write the type after a colon."),
        ),
        Kind::Step => (
            "This is not a step.",
            Some("Write a call, naming line, check, block opener, or request ending."),
        ),
        Kind::ElseWithoutIf => (
            "This branch has no matching `if`.",
            Some(
                "Put it immediately after the preceding branch, at the same indentation as that branch's opener.",
            ),
        ),
        Kind::Handler => (
            "This is not a refusal handler.",
            Some("After `on Code:`, write `ignore`, `fail`, `commit error`, or a naming step."),
        ),
        Kind::HandlerWithoutStep => ("This refusal handler does not follow a step.", None),
    };
    Diagnostic {
        kind,
        severity: Severity::Error,
        at,
        message: message.to_owned(),
        hint: hint.map(str::to_owned),
    }
}

pub(super) fn indentation(at: Position, problem: IndentationProblem) -> Diagnostic {
    let mut diagnostic = error(Kind::Indentation, at);
    diagnostic.hint = Some(match problem {
        IndentationProblem::NonSpace(_) => {
            "Indent with spaces, not tabs or other whitespace.".to_owned()
        }
        IndentationProblem::InvalidUnit(_) => {
            "Use two or four spaces per level throughout the file.".to_owned()
        }
        IndentationProblem::NotMultiple(_, unit) => {
            format!("This file uses {} spaces per level.", unit.spaces())
        }
        IndentationProblem::TooFar(_) => {
            "Move this line back to its body's indentation.".to_owned()
        }
        IndentationProblem::TooLittle(_) => "Indent this line to match its body.".to_owned(),
    });
    diagnostic
}
