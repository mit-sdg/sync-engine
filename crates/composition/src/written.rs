//! What was written, before checking it against the app and concept schemas.

mod expression;

pub use expression::*;

use crate::Position;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located<T> {
    pub at: Position,
    pub value: T,
}

pub type Name = Located<String>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Composition {
    pub declarations: Vec<Declaration>,
}

pub type Declaration = Located<Form>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    Reaction(Reaction),
    Request(Request),
    View(View),
    Computation(Computation),
    Constant(Constant),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    pub name: Name,
    pub trigger: Option<Located<Trigger>>,
    pub where_: Vec<Fact>,
    pub then: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trigger {
    When(Vec<ActionTrigger>),
    After(Vec<ActionTrigger>),
    Started,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionTrigger {
    pub action: QualifiedName,
    pub inputs: Vec<PartBinding>,
    pub outputs: Option<Located<Vec<PartBinding>>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartBinding {
    pub part: Name,
    pub local: Option<Name>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub name: Name,
    pub inputs: Vec<Input>,
    /// The spelling inside the quotes, including escapes.
    pub address: Option<Located<String>>,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub parameter: Parameter,
    pub default: Option<Expr>,
    pub local: Option<Name>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter {
    pub name: Name,
    pub presence: Presence,
    pub kind: Option<Type>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Required,
    Optional,
}

pub type Type = Located<TypeForm>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeForm {
    pub collection: Option<Collection>,
    pub name: TypeName,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeName {
    Local(Vec<Name>),
    Qualified(QualifiedName),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Set,
    Seq,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub at: Position,
    pub count: RowCount,
    pub fields: Vec<Parameter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowCount {
    One,
    Optional,
    Many,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub name: Name,
    pub inputs: Vec<Parameter>,
    pub output: Option<Row>,
    pub body: ViewBody,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewBody {
    Facts(Vec<ViewLine>),
    Reads(Located<Vec<Name>>),
}

pub type ViewLine = Located<ViewLineForm>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewLineForm {
    Fact(FactForm),
    Nested {
        name: Name,
        output: Row,
        body: Vec<ViewLine>,
    },
    OrderBy(Vec<SortKey>),
    Limit(Expr),
    Offset(Expr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortKey {
    pub key: Expr,
    pub descending: Option<Position>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Computation {
    pub name: Name,
    pub inputs: Vec<Parameter>,
    pub output: Row,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constant {
    pub name: Name,
    pub value: Expr,
}

pub type Fact = Located<FactForm>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactForm {
    Name(Binding),
    Each(Each),
    Include {
        fields: Vec<Name>,
        row: Expr,
        otherwise: Option<Located<Otherwise>>,
    },
    Condition(Expr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub pattern: Pattern,
    pub value: Expr,
    pub otherwise: Option<Located<Otherwise>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pattern {
    Name(Name),
    Row(Located<Vec<Name>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Otherwise {
    None,
    Error(Name),
}

pub type Step = Located<StepForm>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepForm {
    pub action: StepAction,
    pub handlers: Vec<Handler>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepAction {
    Call(Call),
    Name(Binding),
    Check {
        condition: Expr,
        otherwise: Name,
    },
    If {
        branches: Vec<Branch>,
        else_: Option<Located<Vec<Step>>>,
    },
    ForEach {
        each: Each,
        body: Vec<Step>,
    },
    Answer(Answer),
    Fail(Name),
    CommitError(Name),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub at: Position,
    pub test: Test,
    pub body: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Test {
    Condition(Expr),
    Lookup {
        name: Name,
        value: Expr,
        filter: Option<Expr>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Fields(Vec<AnswerField>),
    Call(Call),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerField {
    pub name: Name,
    pub value: Option<Expr>,
}

pub type Handler = Located<HandlerForm>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandlerForm {
    pub code: Name,
    pub action: Located<HandlerAction>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandlerAction {
    Ignore,
    Fail(Name),
    CommitError(Name),
    Name(Binding),
}
