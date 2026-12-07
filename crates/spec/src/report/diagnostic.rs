use std::fmt;

use crate::Position;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A stable diagnostic kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    IndentedFirstLine,
    TabInIndentation,
    IndentationUnit,
    OddIndentation,
    IndentedTooFar,
    IndentedTooLittle,
    MissingHeader,
    MalformedHeader,
    LineOutsideSection,
    UnknownSection,
    IndentedSection,
    DuplicateSection,
    SectionOutOfOrder,
    MissingSection,
    UnrecognizedLine,
    MalformedSignature,
    MalformedRefusal,
    ReservedWhere,
    RefusalInQuery,
    ActionOutputShape,
    EmptyActionOutputs,
    QueryNeedsOutputs,
    SignatureNameCase,
    DuplicateSignature,
    DuplicatePart,
    PartTypeWordCount,
    SubsetPartType,
    SingletonPartType,
    UnnamedPartCollection,
    RefusalCodeCase,
    DuplicateRefusal,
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
    SingleClassificationValue,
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
    DisjointStageContainment,
    AccidentalSubset,
    KeywordLikeField,
    NearValueType,
    ImplicitSetSingular,
    SingularLookingSetName,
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
