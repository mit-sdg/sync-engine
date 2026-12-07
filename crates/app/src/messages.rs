//! Diagnostic kinds, wording, and hints.

use source::IndentationProblem;

use crate::{Diagnostic, Position, Severity};

/// A stable diagnostic kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    MissingHeader,
    MalformedHeader,
    IndentedFirstLine,
    MissingSection,
    DuplicateSection,
    IndentedSection,
    IndentationCharacter,
    IndentationUnit,
    OddIndentation,
    IndentedTooFar,
    IndentedTooLittle,
    MalformedInstance,
    UnknownConcept,
    DuplicateInstance,
    UnknownParameter,
    DuplicateParameter,
    MissingParameter,
    UnknownInstance,
    NotOwnedType,
    DuplicateType,
}

pub(crate) enum Problem<'a> {
    MissingHeader,
    MalformedHeader,
    IndentedFirstLine,
    MissingSection,
    DuplicateSection,
    IndentedSection,
    BadIndentation(IndentationProblem),
    MalformedInstance,
    UnknownConcept(&'a str),
    DuplicateInstance(&'a str),
    UnknownParameter(&'a str, &'a str),
    DuplicateParameter(&'a str),
    MissingParameter(&'a str, &'a str),
    UnknownInstance(&'a str),
    NotOwnedType(&'a str, &'a str),
    DuplicateType(&'a str, &'a str),
}

impl Problem<'_> {
    pub(crate) fn at(self, at: Position) -> Diagnostic {
        use Kind as K;

        let (kind, message, hint): (_, String, String) = match self {
            Self::MissingHeader => (
                K::MissingHeader,
                "The application header is missing.".into(),
                "Start the file with an application name, as in `app Blog`.".into(),
            ),
            Self::MalformedHeader => (
                K::MalformedHeader,
                "This line is not an application header.".into(),
                "Write `app` followed by a name, as in `app Blog`.".into(),
            ),
            Self::IndentedFirstLine => (
                K::IndentedFirstLine,
                "The application header is indented.".into(),
                "Start the header at the left margin.".into(),
            ),
            Self::MissingSection => (
                K::MissingSection,
                "The `concepts` section is missing.".into(),
                "Write `concepts` at the left margin below the application header.".into(),
            ),
            Self::DuplicateSection => (
                K::DuplicateSection,
                "The `concepts` section appears more than once.".into(),
                "List all instances in one `concepts` section.".into(),
            ),
            Self::IndentedSection => (
                K::IndentedSection,
                "The `concepts` heading is indented.".into(),
                "Start the heading at the left margin.".into(),
            ),
            Self::BadIndentation(problem) => indentation(problem),
            Self::MalformedInstance => (
                K::MalformedInstance,
                "This line is not a concept instance.".into(),
                "Write a concept name, optionally `as Instance`, then any bindings in brackets, as in `Posting as News [Author = Accounting.User]`.".into(),
            ),
            Self::UnknownConcept(concept) => (
                K::UnknownConcept,
                format!("There is no concept named `{concept}`."),
                "Use the name in a checked concept's header.".into(),
            ),
            Self::DuplicateInstance(instance) => (
                K::DuplicateInstance,
                format!("The instance name `{instance}` is already used."),
                "Use `as` to give this instance a different name.".into(),
            ),
            Self::UnknownParameter(concept, parameter) => (
                K::UnknownParameter,
                format!("`{concept}` has no parameter named `{parameter}`."),
                "Use a parameter from the concept's header.".into(),
            ),
            Self::DuplicateParameter(parameter) => (
                K::DuplicateParameter,
                format!("The parameter `{parameter}` is filled more than once."),
                "Fill each parameter once. Join alternative types with `or`.".into(),
            ),
            Self::MissingParameter(instance, parameter) => (
                K::MissingParameter,
                format!("The instance `{instance}` does not fill its `{parameter}` parameter."),
                "Fill it in brackets, as in `[Author = Accounting.User]`.".into(),
            ),
            Self::UnknownInstance(instance) => (
                K::UnknownInstance,
                format!("There is no instance named `{instance}` in this application."),
                "Use a name from the `concepts` section, using its `as` name if it has one.".into(),
            ),
            Self::NotOwnedType(instance, member) => (
                K::NotOwnedType,
                format!("`{instance}.{member}` does not name a member type that `{instance}` owns."),
                "Use the member type of a top-level set the instance owns, as in `Posting.Post`.".into(),
            ),
            Self::DuplicateType(instance, member) => (
                K::DuplicateType,
                format!("`{instance}.{member}` is listed more than once for this parameter."),
                "List each type only once.".into(),
            ),
        };
        Diagnostic {
            kind,
            severity: Severity::Error,
            at,
            message,
            hint: Some(hint),
        }
    }
}

fn indentation(problem: IndentationProblem) -> (Kind, String, String) {
    use IndentationProblem::*;
    use Kind as K;

    match problem {
        NonSpace(unit) => (
            K::IndentationCharacter,
            "Indentation may contain only spaces.".into(),
            format!("Indent the instance with {} spaces.", unit.spaces()),
        ),
        InvalidUnit(spaces) => (
            K::IndentationUnit,
            format!("The first instance is indented with {spaces} spaces."),
            "Indent instances with two or four spaces.".into(),
        ),
        NotMultiple(spaces, unit) => (
            K::OddIndentation,
            format!(
                "An indentation of {spaces} spaces is not a multiple of {}.",
                unit.spaces()
            ),
            format!("Indent the instance with {} spaces.", unit.spaces()),
        ),
        TooFar(_) => (
            K::IndentedTooFar,
            "This instance is indented too far.".into(),
            "Indent each instance one level under `concepts`.".into(),
        ),
        TooLittle(_) => (
            K::IndentedTooLittle,
            "This instance is not indented.".into(),
            "Indent each instance one level under `concepts`.".into(),
        ),
    }
}
