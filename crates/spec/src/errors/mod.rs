//! Every error and warning, with its wording, in one place so the messages can
//! be reviewed together.

use std::fmt;

mod checking;
mod reading;
mod uniqueness_and_containment;
mod warnings;

pub use checking::*;
pub use reading::*;
pub use uniqueness_and_containment::*;
pub use warnings::*;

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
    IndentedFirstLine,
    TabInIndentation,
    OddIndentation,
    IndentedTooFar,
    IndentedTooLittle,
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
    DuplicateParameter,
    ParameterSetName,
    DuplicateDeclaration,
    DuplicateMemberType,
    MissingSetSingular,
    SingletonSingular,
    SingletonNameCollision,
    SubsetWordCount,
    SubsetSingular,
    UnknownSubsetSet,
    DuplicateSubset,
    StageDeclaration,
    DuplicateField,
    FieldTypeWordCount,
    SingletonFieldType,
    UnknownSubsetMember,
    MissingCollectionSingular,
    CollectionSingularMismatch,
    NamedCollectionSingular,
    SeqFieldBlock,
    OptionalCollection,
    UniqueCollection,
    UniqueSingletonField,
    ClassificationValuesDiffer,
    ClassificationTypeCollision,
    RepeatedClassificationValue,
    SharedStageValue,
    OwnSubsetAsStage,
    /// A bug in this crate, never a mistake in the file.
    Internal,
    // Checking: uniqueness and containment
    UnknownUniqueField,
    UniqueSingletonLine,
    RepeatedUniqueField,
    RepeatedUnique,
    OptionalUniqueField,
    ContainmentSubjectWordCount,
    UnknownContainmentMember,
    UnknownContainmentSubject,
    UnknownContainmentTarget,
    WholeSetContainment,
    EqualContainmentSubsets,
    RepeatedContainment,
    SelfContainment,
    ContainmentSetName,
    // Checking: near misses
    AccidentalSubset,
    KeywordLikeField,
    NearValueType,
    ImplicitSetSingular,
    ImplicitParameterSingular,
    PairFieldShadowsElementField,
    ValueTypeIsSetName,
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
    Capitalize(String),
    Lowercase(String),
    RemoveWord(String),
    AddOr,
    AddAnd,
    /// Prose that starts with something close to `Rule:`.
    RuleMarker,
    EmptyRule,
    ModifierOrder,
    /// A classification written at the top level instead of inside a set.
    ClassificationOutsideSet,
}

fn error(
    kind: Kind,
    at: Position,
    message: impl Into<String>,
    hint: impl Into<String>,
) -> Diagnostic {
    Diagnostic {
        kind,
        severity: Severity::Error,
        at,
        message: message.into(),
        hint: Some(hint.into()),
    }
}

fn warning(kind: Kind, at: Position, message: String, hint: Option<String>) -> Diagnostic {
    Diagnostic {
        kind,
        severity: Severity::Warning,
        at,
        message,
        hint,
    }
}
