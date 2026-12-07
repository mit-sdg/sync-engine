use super::{Located, Name, TypeName};

pub type Expr = Located<Expression>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expression {
    Name(Name),
    ConceptMember(QualifiedName),
    Literal(Literal),
    Now,
    Call(Call),
    Fields {
        row: Box<Expr>,
        fields: Vec<Name>,
    },
    List(Vec<Expr>),
    Parenthesized(Box<Expr>),
    Comprehension(Box<Comprehension>),
    Not {
        operators: Vec<crate::Position>,
        operand: Box<Expr>,
    },
    Presence {
        op: Located<PresenceTest>,
        operand: Box<Expr>,
    },
    Compare {
        left: Box<Expr>,
        op: Located<Comparison>,
        right: Box<Expr>,
    },
    IsKind {
        value: Box<Expr>,
        article: Located<Article>,
        kind: TypeName,
    },
    And(Junction),
    Or(Junction),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QualifiedName {
    pub concept: Name,
    pub item: Name,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Literal {
    /// The spelling inside the quotes, including escapes.
    Text(String),
    Number(String),
    Flag(bool),
    Classification(Name),
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub target: CallTarget,
    pub arguments: Vec<Argument>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallTarget {
    Local(Name),
    Concept(QualifiedName),
}

pub type Argument = Located<ArgumentForm>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgumentForm {
    Labelled { name: Name, value: Expr },
    Shorthand { name: Name, fields: Vec<Name> },
    Unlabelled(Expr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Each {
    pub name: Name,
    pub list: Expr,
    pub filter: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comprehension {
    pub each: Each,
    pub select: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Junction {
    pub first: Box<Expr>,
    pub rest: Vec<(crate::Position, Expr)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Is,
    IsNot,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    In,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresenceTest {
    Exists,
    No,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Article {
    A,
    An,
}
