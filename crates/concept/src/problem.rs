//! Problems found while reading and checking.

use source::IndentationProblem;

use crate::{Position, schema::Owner, written::Collection};

#[derive(Debug)]
pub(crate) struct Problem {
    pub what: ProblemKind,
    pub at: Position,
}

impl ProblemKind {
    pub fn at(self, at: Position) -> Problem {
        Problem { what: self, at }
    }
}

impl From<IndentationProblem> for ProblemKind {
    fn from(problem: IndentationProblem) -> Self {
        match problem {
            IndentationProblem::NonSpace(unit) => Self::TabInIndentation(unit.spaces()),
            IndentationProblem::InvalidUnit(spaces) => Self::IndentationUnit(spaces),
            IndentationProblem::NotMultiple(spaces, unit) => {
                Self::OddIndentation(spaces, unit.spaces())
            }
            IndentationProblem::TooFar(levels) => Self::IndentedTooFar(levels),
            IndentationProblem::TooLittle(levels) => Self::IndentedTooLittle(levels),
        }
    }
}

#[derive(Debug)]
pub(crate) enum ProblemKind {
    DuplicateParameter(String),
    ParameterSetName(String),
    DuplicateDeclaration(String),
    DuplicateMemberType(String),
    MissingSetSingular(String, Collection),
    SingletonSingular(String),
    SingletonNameCollision(String),
    SubsetWordCount,
    UnknownSubsetSet(String, bool),
    DuplicateSubset(String, String),
    StageDeclaration(String, String),
    DuplicateField(String),
    FieldTypeWordCount,
    SingletonFieldType(String),
    UnknownSubsetMember(String, String, MissingSubset),
    MissingCollectionSingular(String),
    CollectionSingularMismatch(String, String),
    OptionalCollection,
    UniqueCollection,
    UniqueSingletonField(String),
    ClassificationTypeCollision(String),
    ClassificationValuesDiffer(String),
    RepeatedClassificationValue(String, String),
    SharedStageValue(String, String),
    SingleClassificationValue(String, String),
    OwnSubsetAsStage(String, String),
    StageInheritanceCycle(String, String),
    SubsetSingular,
    NamedCollectionSingular,
    IndentedFirstLine(String),
    TabInIndentation(usize),
    IndentationUnit(usize),
    OddIndentation(usize, usize),
    IndentedTooFar(usize),
    IndentedTooLittle(usize),
    MissingHeader,
    MalformedHeader(Option<String>),
    LineOutsideSection,
    UnknownSection(String, Option<&'static str>),
    IndentedSection(&'static str),
    DuplicateSection(&'static str),
    SectionOutOfOrder(&'static str),
    MissingSection(&'static str),
    UnrecognizedLine(bool, Result<String, Box<Edit>>),
    MalformedSignature(Option<Box<Edit>>),
    MalformedRefusal(Option<Box<Edit>>),
    ReservedWhere,
    RefusalInQuery,
    ActionOutputShape,
    EmptyActionOutputs,
    QueryNeedsOutputs,
    SignatureNameCase(String),
    DuplicateSignature(String),
    DuplicatePart(String),
    PartTypeWordCount,
    SubsetPartType(String, String),
    SingletonPartType(String),
    UnnamedPartCollection(Collection),
    RefusalCodeCase(String),
    DuplicateRefusal(String),
    MissingWith,
    EmptyWith,
    SeqFieldBlock,
    UnknownUniqueField(String),
    UniqueSingletonLine,
    RepeatedUniqueField(String),
    RepeatedUnique,
    OptionalUniqueField(String),
    ContainmentSubjectWordCount,
    UnknownContainmentMember(String),
    ContainmentSetName(Box<ContainmentSpelling>),
    UnknownContainmentSubject(String, String),
    UnknownContainmentTarget(String, String),
    SelfContainment(String),
    RepeatedContainment,
    WholeSetContainment(String, String),
    EqualContainmentSubsets(Box<(String, String, String)>),
    DisjointStageContainment(String, String),
    AccidentalSubset(Box<SubsetSpelling>),
    KeywordLikeField(String, String),
    NearValueType(String, String),
    ImplicitSetSingular(String, Box<(String, String, Collection)>),
    SingularLookingSetName(String, String, Collection),
    ImplicitParameterSingular(String, String),
    PairFieldShadowsElementField(String, Box<(String, Option<String>)>),
    ValueTypeNameInUse(
        String,
        ValueTypeNameUse,
        Option<Box<(String, String)>>,
        ValueTypeSite,
    ),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ValueTypeNameUse {
    Set,
    ClassificationValue,
    SubsetQualifier,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ValueTypeSite {
    Field,
    ActionInput,
    QueryInput,
    Output,
}

#[derive(Debug)]
pub(crate) enum MissingSubset {
    Member,
    Qualifier,
}

#[derive(Debug)]
pub(crate) enum Edit {
    Keyword {
        written: String,
        keyword: &'static str,
    },
    Capitalize(String),
    Lowercase(String),
    RemoveWord(String),
    InsertKeyword(&'static str),
    CloseSingular,
    OpenSingular,
}

#[derive(Debug)]
pub(crate) struct ContainmentSpelling {
    pub set: String,
    pub member: String,
    pub qualifier: Option<String>,
    pub target: String,
}

#[derive(Debug)]
pub(crate) struct SubsetSpelling {
    pub qualifier: String,
    pub base: String,
    pub parent: String,
    pub owner_set: String,
    pub owner: Owner,
    pub collection: Collection,
}
