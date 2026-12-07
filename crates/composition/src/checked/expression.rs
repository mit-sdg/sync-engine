use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub site: Site,
    pub value: Value,
    pub form: Expression,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expression {
    Binding(BindingId),
    Constant(DeclarationId),
    Literal(Literal),
    Now,
    Call(Box<Invocation>),
    Aggregate(Aggregate, Box<Expr>),
    Fields { row: Box<Expr>, path: Vec<Field> },
    List(Vec<Expr>),
    Record(Vec<Argument>),
    Comprehension(Box<Each>, Box<Expr>),
    Not { count: usize, operand: Box<Expr> },
    Presence(PresenceTest, Box<Expr>),
    Compare(Comparison, Box<Expr>, Box<Expr>),
    Member(Box<Expr>, Identity),
    IsKind(Box<Expr>, Identity),
    And(Vec<Expr>),
    Or(Vec<Expr>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Literal {
    /// The spelling inside the quotes, including escapes.
    Text(String),
    Number(String),
    Flag(bool),
    Classification(String),
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aggregate {
    Count,
    Sum,
    Min,
    Max,
    Distinct,
    First,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ConceptCall {
    pub instance: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Action(ConceptCall),
    Query(ConceptCall),
    View(DeclarationId),
    Computation(DeclarationId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub target: Target,
    pub arguments: Vec<Argument>,
    pub signature: Signature,
    pub membership_checks: Vec<MemberCheck>,
    pub skip_on_missing: Vec<String>,
    pub errors: Vec<ErrorSource>,
    pub(crate) condition: Option<Site>,
}

impl Invocation {
    pub(crate) fn action(&self) -> Option<&ConceptCall> {
        match &self.target {
            Target::Action(action) => Some(action),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberCheck {
    pub part: String,
    pub identity: Identity,
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argument {
    pub part: String,
    pub value: Expr,
}
