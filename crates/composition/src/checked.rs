//! Resolved composition declarations for code generation and flow analysis.

mod body;
mod expression;
mod graph;

pub use crate::syntax::{Comparison, PresenceTest, RowCount};
pub use body::*;
pub use expression::*;
pub use graph::*;

use crate::Position;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Site {
    pub file: usize,
    pub at: Position,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DeclarationId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BindingId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypeId(pub usize);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    pub declarations: Vec<Declaration>,
    pub types: Vec<Type>,
    pub ordering: Vec<Ordering>,
    pub graph: TriggerGraph,
    /// The possible paths of each request, in deterministic review text.
    pub flow_tree: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    pub site: Site,
    pub body: Body,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Request(Request),
    Reaction(Reaction),
    View(View),
    Computation(Signature),
    Constant(Expr),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    pub instance: String,
    pub member: String,
    pub set: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Unit,
    Value(String),
    Scalar(Scalar),
    Identity(Vec<Identity>),
    Classification {
        concept: String,
        name: String,
    },
    List {
        element: Value,
        order: ListOrder,
    },
    Row {
        fields: Vec<Field>,
        source: RowSource,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scalar {
    Flag,
    Instant,
    Number,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListOrder {
    Set,
    Sequence,
    Rows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowSource {
    Fields,
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Value {
    pub ty: TypeId,
    pub presence: Presence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Presence {
    Present,
    MaybeMissing,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Field {
    pub name: String,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ordering {
    pub site: Site,
    pub ty: TypeId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub inputs: Vec<Field>,
    pub result: ResultShape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResultShape {
    Predicate,
    Row { count: RowCount, fields: Vec<Field> },
}
