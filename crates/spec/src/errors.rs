//! Every error and warning, with its wording, in one place so the messages can
//! be reviewed together.

use std::fmt;

use crate::written::Collection;

/// Where something is in a `.concept` file. Lines and columns start at 1, and
/// columns count characters, not bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// What went wrong. Tests match on the kind, so the wording can change freely.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    TabInIndentation,
    OddIndentation,
    IndentationJump,
    MissingHeader,
    MalformedHeader,
    LineOutsideSection,
    UnknownSection,
    DuplicateSection,
    SectionOutOfOrder,
    MissingSection,
    UnrecognizedLine,
    MissingWith,
    EmptyWith,
    UnexpectedIndent,
    DuplicateParameter,
    ParameterSetName,
    DuplicateDeclaration,
    DuplicateMemberType,
    MissingSetSingular,
    SingletonSingular,
    SingletonNameCollision,
    SubsetWordCount,
    UnknownSubsetSet,
    DuplicateSubset,
    StageDeclaration,
    DuplicateField,
    FieldTypeWordCount,
    SingletonFieldType,
    UnknownSubsetMember,
    MissingCollectionSingular,
    OptionalCollection,
    UniqueCollection,
    UniqueSingletonField,
    ClassificationValuesDiffer,
    RepeatedClassificationValue,
    SharedStageValue,
    /// A bug in this crate, never a mistake in the file.
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: Kind,
    pub severity: Severity,
    pub at: Position,
    pub message: String,
    pub hint: Option<String>,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(
            f,
            "{}:{}: {}: {}",
            self.at.line, self.at.column, severity, self.message
        )?;
        if let Some(hint) = &self.hint {
            write!(f, "\n  {hint}")?;
        }
        Ok(())
    }
}

/// A suggestion for a line that matches no form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    /// A word that is one letter away from a keyword, or a keyword in the wrong case.
    Keyword {
        written: String,
        keyword: &'static str,
    },
    /// Prose that starts with something close to `Rule:`.
    RuleMarker,
    /// A classification written at the top level instead of inside a set.
    ClassificationOutsideSet,
}

fn error(kind: Kind, at: Position, message: impl Into<String>, hint: Option<String>) -> Diagnostic {
    Diagnostic {
        kind,
        severity: Severity::Error,
        at,
        message: message.into(),
        hint,
    }
}

pub fn tab_in_indentation(at: Position) -> Diagnostic {
    error(
        Kind::TabInIndentation,
        at,
        "This line is indented with a tab.",
        Some("Indent with two spaces per level.".into()),
    )
}

pub fn odd_indentation(at: Position, spaces: usize) -> Diagnostic {
    error(
        Kind::OddIndentation,
        at,
        format!("This line is indented by {spaces} spaces, which is not a whole number of levels."),
        Some("Indent with two spaces per level.".into()),
    )
}

pub fn indentation_jump(at: Position) -> Diagnostic {
    error(
        Kind::IndentationJump,
        at,
        "This line is indented more than one level deeper than the line above it.",
        Some("Indent one level (two spaces) at a time.".into()),
    )
}

pub fn missing_header(at: Position) -> Diagnostic {
    error(
        Kind::MissingHeader,
        at,
        "The file does not start with a concept header.",
        Some(
            "Start with `concept Name [Parameter, ...]`, for example `concept Publishing [Item]`."
                .into(),
        ),
    )
}

pub fn malformed_header(at: Position) -> Diagnostic {
    error(
        Kind::MalformedHeader,
        at,
        "This is not a concept header.",
        Some(
            "Write `concept Name` or `concept Name [Parameter, ...]`; names start with an uppercase letter."
                .into(),
        ),
    )
}

pub fn line_outside_section(at: Position) -> Diagnostic {
    error(
        Kind::LineOutsideSection,
        at,
        "This indented line comes before any section.",
        Some("Put it under `purpose`, `principle`, `state`, `actions`, or `queries`.".into()),
    )
}

pub fn unknown_section(at: Position, written: &str, suggestion: Option<&str>) -> Diagnostic {
    let hint = match suggestion {
        Some(section) => format!("Did you mean `{section}`?"),
        None => "The sections are `purpose`, `principle`, `state`, `actions`, and `queries`; their content is indented.".into(),
    };
    error(
        Kind::UnknownSection,
        at,
        format!("`{written}` is not a section."),
        Some(hint),
    )
}

pub fn duplicate_section(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::DuplicateSection,
        at,
        format!("The `{section}` section appears more than once."),
        Some("Merge the two into one section.".into()),
    )
}

pub fn section_out_of_order(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::SectionOutOfOrder,
        at,
        format!("The `{section}` section is out of order."),
        Some(
            "The sections go in this order: `purpose`, `principle`, `state`, `actions`, `queries`."
                .into(),
        ),
    )
}

pub fn missing_section(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::MissingSection,
        at,
        format!("The concept has no `{section}` section."),
        Some("Every concept has `purpose`, `principle`, `state`, and `actions`; only `queries` may be left out.".into()),
    )
}

pub fn unrecognized_line(at: Position, top_level: bool, hint: Option<Hint>) -> Diagnostic {
    let message = if top_level {
        "This line is not a declaration, a containment sentence, or a `Rule:` line."
    } else {
        "This line is not a field, a classification, a `unique` line, or a `Rule:` line."
    };
    let hint = hint.map(|hint| match hint {
        Hint::Keyword { written, keyword } => {
            format!("Did you mean `{keyword}` instead of `{written}`?")
        }
        Hint::RuleMarker => "Prose goes on a line that starts with `Rule:`.".to_string(),
        Hint::ClassificationOutsideSet => {
            "A classification is a field: put it inside a set, under `a set of ... with`."
                .to_string()
        }
    });
    error(Kind::UnrecognizedLine, at, message, hint)
}

pub fn missing_with(at: Position) -> Diagnostic {
    error(
        Kind::MissingWith,
        at,
        "This line has lines indented under it, but does not end in `with`.",
        Some("Add `with` at the end of the line, or unindent the lines under it.".into()),
    )
}

pub fn empty_with(at: Position) -> Diagnostic {
    error(
        Kind::EmptyWith,
        at,
        "This line ends in `with`, but nothing is indented under it.",
        Some("Indent at least one field under it, or remove `with`.".into()),
    )
}

pub fn unexpected_indent(at: Position) -> Diagnostic {
    error(
        Kind::UnexpectedIndent,
        at,
        "Nothing can be indented under this line.",
        Some("Only a line ending in `with` has lines indented under it.".into()),
    )
}

pub fn internal(at: Position, what: &str) -> Diagnostic {
    error(
        Kind::Internal,
        at,
        format!(
            "Internal error while reading this line ({what}). This is a bug in the reader, not in the file."
        ),
        None,
    )
}

fn check_error(kind: Kind, at: Position, message: String, hint: impl Into<String>) -> Diagnostic {
    error(kind, at, message, Some(hint.into()))
}

pub fn duplicate_parameter(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateParameter,
        at,
        format!("The parameter `{name}` appears more than once."),
        "List the parameter once in the concept header.",
    )
}

pub fn parameter_set_name(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::ParameterSetName,
        at,
        format!("The name `{name}` is reserved for a parameter's set."),
        "Use the parameter as the member type, or give this set a different name.",
    )
}

pub fn duplicate_declaration(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateDeclaration,
        at,
        format!("`{name}` is already declared."),
        "Merge the declarations or give this one a different name.",
    )
}

pub fn duplicate_member_type(at: Position, member: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateMemberType,
        at,
        format!("Another set already has member type `{member}`."),
        "Use one set for this member type, or give this set a different singular.",
    )
}

pub fn missing_set_singular(at: Position, name: &str, collection: Collection) -> Diagnostic {
    let collection = match collection {
        Collection::Set => "set",
        Collection::Seq => "seq",
    };
    check_error(
        Kind::MissingSetSingular,
        at,
        format!("The name `{name}` has no final `s` to remove."),
        format!("Write the member type in parentheses, as in `a {collection} of People (Person)`."),
    )
}

pub fn singleton_singular(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::SingletonSingular,
        at,
        format!("The singleton `{name}` cannot declare a singular."),
        "Remove the name in parentheses.",
    )
}

pub fn singleton_name_collision(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::SingletonNameCollision,
        at,
        format!("The singleton name `{name}` is already used by a set, member type, or parameter."),
        "Give the singleton a different name.",
    )
}

pub fn subset_word_count(at: Position) -> Diagnostic {
    error(
        Kind::SubsetWordCount, at,
        "A subset name takes one qualifier and one set or member name.",
        Some("Use one qualifier and write the relationship separately, as in `a Trusted User is Verified`.".into()),
    )
}

pub fn unknown_subset_set(at: Position, name: &str, collection: bool) -> Diagnostic {
    let (form, example) = if collection {
        ("set name", "a set of Verified Users")
    } else {
        ("member type", "an optional Featured User")
    };
    check_error(
        Kind::UnknownSubsetSet,
        at,
        format!("`{name}` is not a known {form} for this subset."),
        format!("Use the {form} of a declared set or a parameter's set, as in `{example}`."),
    )
}

pub fn duplicate_subset(at: Position, qualifier: &str, set: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateSubset,
        at,
        format!("The subset `{qualifier} {set}` is already declared."),
        "Merge the declarations or choose a different qualifier.",
    )
}

pub fn stage_declaration(at: Position, qualifier: &str, set: &str) -> Diagnostic {
    check_error(
        Kind::StageDeclaration,
        at,
        format!("`{qualifier}` is a classification value, so its stage must be declared as a set."),
        format!(
            "Write `a set of {qualifier} {set}` to add fields to the stage, or choose a different qualifier."
        ),
    )
}

pub fn duplicate_field(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateField,
        at,
        format!("The field name `{name}` is already used in this block's scope."),
        "Give this field a different name, or remove the repeated field.",
    )
}

pub fn field_type_word_count(at: Position) -> Diagnostic {
    error(
        Kind::FieldTypeWordCount,
        at,
        "A field type can have at most two words.",
        Some(
            "Use one type name or a qualifier followed by a member type, as in `a Verified User`."
                .into(),
        ),
    )
}

pub fn singleton_field_type(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::SingletonFieldType,
        at,
        format!("A field cannot hold the singleton `{name}`."),
        "Use a value type or the member type of a set.",
    )
}

pub fn unknown_subset_member(at: Position, qualifier: &str, member: &str) -> Diagnostic {
    check_error(
        Kind::UnknownSubsetMember,
        at,
        format!("`{qualifier} {member}` does not name a member of a known subset."),
        format!(
            "Declare that subset, or use `{member}` if the field need not require membership in it."
        ),
    )
}

pub fn missing_collection_singular(at: Position, plural: &str) -> Diagnostic {
    check_error(
        Kind::MissingCollectionSingular,
        at,
        format!("The collection field type `{plural}` has no final `s` to remove."),
        "Write the element type in parentheses, as in `a set of People (Person)`.",
    )
}

pub fn optional_collection(at: Position) -> Diagnostic {
    error(
        Kind::OptionalCollection,
        at,
        "A collection field cannot be optional.",
        Some("Remove `optional`. An empty collection already means there are no elements.".into()),
    )
}

pub fn unique_collection(at: Position) -> Diagnostic {
    error(
        Kind::UniqueCollection, at,
        "A collection field cannot be unique.",
        Some("Put the field on the element's side (`a set of Learners with an optional Team`), or use a membership set with `a unique Learner`.".into()),
    )
}

pub fn unique_singleton_field(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::UniqueSingletonField,
        at,
        format!("The singleton's field `{name}` cannot be unique."),
        "Remove `unique` from the field.",
    )
}

pub fn classification_values_differ(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::ClassificationValuesDiffer,
        at,
        format!("The classification type `{name}` already has different values."),
        "Use the same values or give this classification type another name.",
    )
}

pub fn repeated_classification_value(at: Position, name: &str, value: &str) -> Diagnostic {
    check_error(
        Kind::RepeatedClassificationValue,
        at,
        format!("The classification `{name}` lists `{value}` more than once."),
        "List each value once.",
    )
}

pub fn shared_stage_value(at: Position, value: &str, set: &str) -> Diagnostic {
    check_error(
        Kind::SharedStageValue,
        at,
        format!("Another classification already defines the stage `{value} {set}`."),
        "Give the shared value a different name in one of the classifications.",
    )
}
