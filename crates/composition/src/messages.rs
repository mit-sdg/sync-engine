use source::IndentationProblem;

use crate::{Diagnostic, Position, Severity};

/// A stable kind of composition diagnostic.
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
    DuplicateDeclaration,
    DuplicateBinding,
    UnknownName,
    UnknownInstance,
    UnknownCall,
    UnknownType,
    CannotInfer,
    TypeMismatch,
    ClassificationValue,
    ActionInRead,
    ExpectedAction,
    UnknownPart,
    DuplicatePart,
    MissingPart,
    UnlabelledArgument,
    MissingArgument,
    SkippedManyCall,
    ExpectedList,
    ExpectedCondition,
    UnknownField,
    RowPattern,
    ActionRow,
    NoValue,
    UnknownOwnedSet,
    KindTest,
    UnorderedType,
    MissingComparison,
    CompareNone,
    PresenceTest,
    MissingOtherwise,
    UnexpectedOtherwise,
    ExpectedLookup,
    RequestOnly,
    MissingExit,
    AfterExit,
    AnswerShape,
    AnswerLookup,
    AnswerCall,
    HandlerCall,
    UnknownRefusal,
    RepeatedHandler,
    IgnoredOutput,
    HandlerBinding,
    TriggerAction,
    TriggerBindings,
    TotalView,
    MissingViewField,
    OptionalViewField,
    NestedViewField,
    DuplicateRead,
    ConditionNotFound,
    RecursiveView,
    ReactionCycle,
    SiblingThenRead,
    SiblingWhereRead,
    EarlierReactionWrite,
    UncheckedClientIdentity,
    InvalidDefault,
    MissingComputationOutput,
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
        Kind::DuplicateDeclaration => (
            "This declaration name is already used.",
            Some("Use a different name in this namespace."),
        ),
        Kind::DuplicateBinding => (
            "This name is already bound in this body.",
            Some("Choose a fresh local name."),
        ),
        Kind::UnknownName => (
            "This name is not bound here.",
            Some("Bind it above this line or use a declared constant."),
        ),
        Kind::UnknownInstance => (
            "This concept instance is not in the app.",
            Some("Use an instance name from the app, including any name given with `as`."),
        ),
        Kind::UnknownCall => (
            "This callable does not exist.",
            Some("Use a declared action, query, view, or computation."),
        ),
        Kind::UnknownType => (
            "This type is unknown or ambiguous.",
            Some("Use a declared type, qualified by its instance if needed."),
        ),
        Kind::CannotInfer => (
            "The type of this value cannot be inferred.",
            Some("Write a type in the header or use the value where a type is known."),
        ),
        Kind::TypeMismatch => (
            "These types do not match.",
            Some("Use a value of the expected type."),
        ),
        Kind::ClassificationValue => (
            "This classification value does not belong to the expected type, or has no unique type.",
            Some("Use a value declared by that classification or give its type."),
        ),
        Kind::ActionInRead => (
            "An action cannot be called here.",
            Some("Call actions in a step; use queries or views to read."),
        ),
        Kind::ExpectedAction => (
            "A bare call step must call an action.",
            Some("Name the result if this is a read."),
        ),
        Kind::UnknownPart => (
            "There is no part by this name.",
            Some("Use a name from the signature."),
        ),
        Kind::DuplicatePart => (
            "This part is supplied more than once.",
            Some("Supply each part at most once."),
        ),
        Kind::MissingPart => (
            "This call leaves out a required part.",
            Some("Supply every required input by name."),
        ),
        Kind::UnlabelledArgument => (
            "Only a one-part call can take an unlabelled argument.",
            Some("Label arguments with their part names."),
        ),
        Kind::MissingArgument => (
            "A possibly missing value cannot fill this required part in a step.",
            Some("Bind it with `otherwise Code` or test that it exists first."),
        ),
        Kind::SkippedManyCall => (
            "This many-row call can be skipped if a required argument is missing.",
            Some("Bind the lookup first if the case should be left out instead."),
        ),
        Kind::ExpectedList => (
            "This expression does not give a list.",
            Some("Use a many-row read or a list expression."),
        ),
        Kind::ExpectedCondition => (
            "This expression does not give true or false.",
            Some("Use `exists …`, a membership test, or a naming line such as `p = …`."),
        ),
        Kind::UnknownField => (
            "This value has no field by that name.",
            Some("Select a column from a row using its declared name."),
        ),
        Kind::RowPattern => (
            "This pattern does not match the row's columns.",
            Some("Name the row first or take apart all of its columns in order."),
        ),
        Kind::ActionRow => (
            "A several-column action output cannot be passed or answered whole.",
            Some("Select a column or take the row apart first."),
        ),
        Kind::NoValue => (
            "This call has no output to use as a value.",
            Some("Write it as a bare action step."),
        ),
        Kind::UnknownOwnedSet => (
            "This is not a top-level set or seq owned by this instance.",
            Some("Use a set declared by that concept whose members it owns."),
        ),
        Kind::KindTest => (
            "This identity kind cannot be tested on this value.",
            Some("Use `is a` to narrow an identity type that allows this kind."),
        ),
        Kind::UnorderedType => (
            "This type cannot be ordered here.",
            Some("Order using an orderable value, not a row, list, or identity."),
        ),
        Kind::MissingComparison => (
            "This operation cannot use a possibly missing value.",
            Some("Test that it exists first, or use a positive `is` or `in` test."),
        ),
        Kind::CompareNone => (
            "`none` is not a value to compare against.",
            Some("Use `no x` or `exists x` to test for a missing value."),
        ),
        Kind::PresenceTest => (
            "This value cannot be tested with `exists` or `no`.",
            Some("Test a lookup or list, use a true/false result directly, or test membership."),
        ),
        Kind::MissingOtherwise => (
            "This step names a lookup without saying what happens when it is missing.",
            Some("Use `otherwise none`, `otherwise Code` in a request, or `if name = …`."),
        ),
        Kind::UnexpectedOtherwise => (
            "This value cannot be missing.",
            Some("Remove `otherwise` or use a lookup that may find nothing."),
        ),
        Kind::ExpectedLookup => (
            "This `if` binding needs a lookup that may find nothing.",
            Some("Use a naming step if the value is always present."),
        ),
        Kind::RequestOnly => (
            "This step or suffix is only allowed in a request.",
            Some("In a reaction, use a condition or `fail Code` as appropriate."),
        ),
        Kind::MissingExit => (
            "A path through this request has no ending.",
            Some("End every path with `answer`, `fail`, or `commit error`."),
        ),
        Kind::AfterExit => (
            "This step cannot run because all preceding paths have ended.",
            Some("Remove it or move it before the exit."),
        ),
        Kind::AnswerShape => (
            "These answers do not have the same shape and type.",
            Some(
                "Write the same fields with matching types, and use `field: none` for a missing field.",
            ),
        ),
        Kind::AnswerLookup => (
            "A possibly missing call cannot be answered directly.",
            Some("Name the lookup first and say what happens with `otherwise`."),
        ),
        Kind::AnswerCall => (
            "Only a view or query can be answered directly.",
            Some("Name the result, then use `answer (fields)`."),
        ),
        Kind::HandlerCall => (
            "A handler needs a step with exactly one action call.",
            Some("Split the step so the handler applies to one call."),
        ),
        Kind::UnknownRefusal => (
            "This action cannot refuse with that code.",
            Some("Use a declared refusal or a generated `<Part>NotFound` code."),
        ),
        Kind::RepeatedHandler => (
            "This refusal already has a handler on this step.",
            Some("Handle each refusal code at most once."),
        ),
        Kind::IgnoredOutput => (
            "This handler leaves a value used later unbound.",
            Some("Supply the output with a naming handler, or end the flow."),
        ),
        Kind::HandlerBinding => (
            "This handler does not supply the step's bindings.",
            Some("Bind the same names to values of the same types."),
        ),
        Kind::TriggerAction => (
            "A reaction trigger must name an action.",
            Some("Use `when` or `after` with a concept action, or `when started` alone."),
        ),
        Kind::TriggerBindings => (
            "These alternative triggers do not bind the same names and types.",
            Some("Rename their parts or split the reaction."),
        ),
        Kind::TotalView => (
            "This line can change how many rows a total view returns.",
            Some("Use an `optional` or `many` result or move the line into a nested field."),
        ),
        Kind::MissingViewField => (
            "No value is bound for this view field.",
            Some("Bind each field named in the result header."),
        ),
        Kind::OptionalViewField => (
            "This view field may be missing but is not marked optional.",
            Some("Mark the field `optional` or ensure its value is present."),
        ),
        Kind::NestedViewField => (
            "This nested field is not named in the enclosing result.",
            Some("Add it to the result header."),
        ),
        Kind::DuplicateRead => (
            "This instance is listed more than once in `reads`.",
            Some("List each instance once."),
        ),
        Kind::ConditionNotFound => (
            "This condition can raise a generated `NotFound`.",
            Some("Test membership first if a non-member should make the condition false."),
        ),
        Kind::RecursiveView => (
            "This call makes a view recursive.",
            Some("Break the cycle or put the walk in a view written in code."),
        ),
        Kind::ReactionCycle => (
            "These reactions form a trigger cycle.",
            Some("Break a `when` or `after` edge in this cycle."),
        ),
        Kind::SiblingThenRead => (
            "This step reads where a sibling may write.",
            Some("Do not rely on the names of siblings to order reads and writes."),
        ),
        Kind::SiblingWhereRead => (
            "This `where` reads the state before a sibling writes.",
            Some("Check that acting on this case still makes sense after the sibling runs."),
        ),
        Kind::EarlierReactionWrite => (
            "This step reads where a reaction from an earlier step may write.",
            Some("Check that the read should see the effects of those reactions."),
        ),
        Kind::UncheckedClientIdentity => (
            "A client identity reaches another concept without a membership test.",
            Some(
                "Test membership in the identity's own concept if a non-member should be rejected.",
            ),
        ),
        Kind::InvalidDefault => (
            "This request default must be a literal or list of literals.",
            Some("Write a fixed value that can be decoded with the input."),
        ),
        Kind::MissingComputationOutput => (
            "A computation cannot return a missing value.",
            Some("Use required output parts in the computation signature."),
        ),
    };
    Diagnostic {
        kind,
        severity: Severity::Error,
        at,
        message: message.to_owned(),
        hint: hint.map(str::to_owned),
    }
}

pub(super) fn skipped_many(at: Position, parts: &[String]) -> Diagnostic {
    let mut diagnostic = error(Kind::SkippedManyCall, at);
    diagnostic.severity = Severity::Warning;
    diagnostic.message = format!(
        "This many-row call can be skipped if a required argument is missing: {}.",
        parts.join(", ")
    );
    diagnostic
}

pub(super) fn condition_not_found(at: Position, call: &str, code: &str) -> Diagnostic {
    let mut diagnostic = error(Kind::ConditionNotFound, at);
    diagnostic.severity = Severity::Warning;
    diagnostic.message = format!("`{call}` can raise `{code}` in this condition.");
    diagnostic
}

pub(super) fn reaction_cycle(at: Position, names: &[&str], call: &str) -> Diagnostic {
    let mut diagnostic = error(Kind::ReactionCycle, at);
    diagnostic.message = format!(
        "Reaction cycle: {} (closed by `{call}`).",
        names.join(" -> ")
    );
    diagnostic
}

pub(super) fn order_read(
    kind: Kind,
    at: Position,
    sibling: &str,
    writer: &str,
    action: &str,
    read: &str,
    instance: &str,
) -> Diagnostic {
    let mut diagnostic = error(kind, at);
    diagnostic.severity = Severity::Warning;
    let write = if sibling == writer {
        format!("`{sibling}` writes it with `{action}`")
    } else {
        format!("`{sibling}` sets off `{writer}`, which writes it with `{action}`")
    };
    diagnostic.message = match kind {
        Kind::SiblingWhereRead => format!(
            "`{read}` reads `{instance}` in `where` before its sibling `{writer}` can write it with `{action}`."
        ),
        Kind::EarlierReactionWrite => format!(
            "`{read}` reads `{instance}` after an earlier step can set off `{writer}`, which writes it with `{action}`."
        ),
        _ => format!("`{read}` reads `{instance}` in `then`; its sibling {write}."),
    };
    diagnostic
}

pub(super) fn unchecked_identity(
    at: Position,
    request: &str,
    input: &str,
    set: &str,
    call: &str,
    part: &str,
) -> Diagnostic {
    let mut diagnostic = error(Kind::UncheckedClientIdentity, at);
    diagnostic.severity = Severity::Warning;
    diagnostic.message = format!(
        "Client input `{input}` of `{request}` can reach `{call}` as `{part}` without a membership test in `{set}`."
    );
    diagnostic
}

pub(super) fn row_argument(diagnostic: &mut Diagnostic, field: &str) {
    diagnostic.hint = Some(format!("Did you mean to pass the row's `.{field}` field?"));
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
