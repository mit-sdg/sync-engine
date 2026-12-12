/// A stable diagnostic kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    IndentedFirstLine,
    MixedIndentation,
    IndentationCharacter,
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
    ClassificationOutsideTopLevelCollection,
    SingleClassificationValue,
    UnknownUniqueField,
    UniqueSingletonLine,
    RepeatedUniqueField,
    RepeatedUnique,
    OptionalUniqueField,
    AccidentalSubset,
    KeywordLikeField,
    NearValueType,
    ImplicitSetSingular,
    SingularLookingSetName,
    ImplicitParameterSingular,
    PairFieldShadowsElementField,
    ValueTypeNameInUse,
}

pub(super) enum ErrorFamily {
    Indentation,
    Content,
}

impl Kind {
    pub(super) fn error_family(self) -> ErrorFamily {
        match self {
            Self::IndentedFirstLine
            | Self::MixedIndentation
            | Self::IndentationCharacter
            | Self::OddIndentation
            | Self::IndentedTooFar
            | Self::IndentedTooLittle
            | Self::IndentedSection => ErrorFamily::Indentation,
            _ => ErrorFamily::Content,
        }
    }
}

/// A diagnostic from reading or checking a `.concept` file.
pub type Diagnostic = source::Diagnostic<Kind>;
