//! Facts emitted by reading and checking, before choosing what to show.

use crate::{Position, schema::Owner, written::Collection};

#[derive(Debug)]
pub(crate) struct Problem {
    pub what: ProblemKind,
    pub at: Position,
    pub needs: Vec<Key>,
    pub declares: Vec<Key>,
}

impl ProblemKind {
    pub fn at(self, at: Position) -> Problem {
        Problem {
            what: self,
            at,
            needs: Vec::new(),
            declares: Vec::new(),
        }
    }
}

impl Problem {
    pub fn needing(mut self, key: Key) -> Self {
        self.needs.push(key);
        self
    }

    pub fn emit(self, problems: &mut Vec<Self>) -> usize {
        let index = problems.len();
        problems.push(self);
        index
    }
}

pub(crate) fn unrecognized(problems: &[Problem], at: Position) -> Option<usize> {
    problems
        .iter()
        .position(|p| p.at == at && matches!(p.what, ProblemKind::UnrecognizedLine(_, Ok(_))))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SetName {
    Written(String),
    // Without a binding, no set spelling can be inferred from a member type.
    UnboundMember(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BlockId {
    Set(SetName),
    Subset(SetName, String),
    Singleton(usize),
    Local(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Set(String),
    Member(String),
    // Unlike a value-type lookup, a required member can be explained by AnyMember.
    RequiredMember(String, MemberSpelling),
    AnyMember,
    MemberOfSet(String),
    Singleton(String),
    Classification(String),
    Qualifier(SetName, String),
    Field(BlockId, String),
    // One lookup with several possible bindings, not several independent needs.
    Any(Vec<Key>),
}

impl Key {
    pub fn matches(&self, contains: &impl Fn(&Self) -> bool) -> bool {
        match self {
            Self::Any(keys) => keys.iter().any(|key| key.matches(contains)),
            Self::RequiredMember(name, _) => {
                contains(&Self::Member(name.clone())) || contains(&Self::AnyMember)
            }
            key => contains(key),
        }
    }

    pub fn written_member_need(&self) -> Option<&str> {
        match self {
            Self::Any(keys) => keys.iter().find_map(Self::written_member_need),
            Self::RequiredMember(word, MemberSpelling::Written) => Some(word),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum MemberSpelling {
    Written,
    Inferred,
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
    UnknownSubsetMember(String, String),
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
    MalformedHeader,
    LineOutsideSection,
    UnknownSection(String, Option<&'static str>),
    DuplicateSection(&'static str),
    SectionOutOfOrder(&'static str),
    MissingSection(&'static str),
    UnrecognizedLine(bool, Result<String, Box<Edit>>),
    MissingWith,
    EmptyWith,
    Internal(HeaderPart),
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
    ValueTypeIsSetName(String, String),
    UnavailableType(String),
}

#[derive(Debug)]
pub(crate) enum HeaderPart {
    Header,
    ConceptName,
    ParameterNames,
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
