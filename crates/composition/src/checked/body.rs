use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub id: BindingId,
    pub name: String,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Each {
    pub local: Local,
    pub list: Expr,
    pub filter: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The request name, or the decoded address.
    pub address: String,
    pub inputs: Vec<Input>,
    pub steps: Vec<Step>,
    /// Absent when every path rejects the request.
    pub answer: Option<Value>,
    /// Client error codes with their origins, including synchronous reaction failures.
    pub errors: Vec<ErrorSource>,
    /// Whether running the request may write.
    pub writes: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub part: String,
    pub local: Local,
    pub default: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorSource {
    pub code: String,
    pub site: Site,
    pub origin: ErrorOrigin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorOrigin {
    BadInput,
    Written,
    CommitError,
    Refusal(ConceptCall),
    NotFound(ConceptCall, String, Identity),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    pub trigger: Trigger,
    pub locals: Vec<Local>,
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
    pub action: ConceptCall,
    pub inputs: Vec<TriggerPart>,
    pub outputs: Vec<TriggerPart>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerPart {
    pub part: String,
    pub local: BindingId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub site: Site,
    pub form: FactForm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactForm {
    Bind(Bind),
    Each(Box<Each>),
    Condition(Expr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bind {
    pub value: Expr,
    pub pattern: Vec<Projection>,
    pub missing: Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projection {
    pub local: Local,
    /// Absent when binding the entire value rather than a column.
    pub field: Option<String>,
    pub missing: Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    Keep,
    SkipCase,
    Fail(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub signature: Signature,
    pub inputs: Vec<Local>,
    pub body: ViewBody,
    pub errors: Vec<ErrorSource>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewBody {
    Facts(Box<ViewRows>),
    Code { reads: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewRows {
    pub result: ResultShape,
    pub fields: Vec<BindingId>,
    pub lines: Vec<ViewLine>,
    pub order_by: Vec<SortKey>,
    pub limit: Option<Expr>,
    pub offset: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewLine {
    Fact(Fact),
    Nested { local: Local, rows: Box<ViewRows> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortKey {
    pub key: Expr,
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ascending,
    Descending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub site: Site,
    pub form: StepForm,
    pub handlers: Vec<Handler>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepForm {
    Call(Expr),
    Bind(Bind),
    Check {
        condition: Expr,
        error: String,
    },
    If {
        branches: Vec<Branch>,
        else_: Vec<Step>,
    },
    ForEach {
        each: Box<Each>,
        body: Vec<Step>,
    },
    Answer(Expr),
    Fail(String),
    CommitError(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub test: Test,
    pub body: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Test {
    Condition(Expr),
    Lookup {
        local: Local,
        value: Expr,
        filter: Option<Expr>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handler {
    pub site: Site,
    pub call: Site,
    pub code: String,
    pub action: HandlerAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandlerAction {
    Ignore,
    Fail(String),
    CommitError(String),
    Bind(Bind),
}
