//! A concept as written, before checking.

use crate::Position;

/// A source name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub at: Position,
}

/// Unparsed concept text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub text: String,
    pub at: Position,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unrecognized {
    pub text: Text,
    pub members: Vec<Member>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Concept {
    pub name: Name,
    pub parameters: Vec<Name>,
    pub purpose: Text,
    pub principle: Text,
    pub state: Vec<TopLevel>,
    pub actions: Vec<Action>,
    pub queries: Option<Vec<Query>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub name: Name,
    pub inputs: Vec<Part>,
    pub outputs: Vec<Part>,
    pub refusals: Vec<Refusal>,
    pub prose: Vec<Text>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub name: Name,
    pub inputs: Vec<Part>,
    pub shape: QueryShape,
    pub outputs: Vec<Part>,
    pub prose: Vec<Text>,
}

/// The number of rows returned by a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryShape {
    One,
    Optional,
    Many,
}

/// An input or output as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: Option<Name>,
    pub count: Count,
    pub words: Vec<Name>,
    pub at: Position,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: Name,
    pub when: Option<Text>,
}

/// An entry directly under `state`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TopLevel {
    Declaration(Declaration),
    Containment(Containment),
    Rule(Text),
    Unrecognized(Unrecognized),
}

/// The count in a declaration or signature part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// `a set of`
    Set,
    /// `a seq of`
    Seq,
    /// `an optional`
    Optional,
    /// `a`
    One,
}

/// A written state declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub count: Count,
    pub words: Vec<Name>,
    /// The explicit singular member type.
    pub singular: Option<Name>,
    pub with: bool,
    pub members: Vec<Member>,
    pub at: Position,
}

impl Declaration {
    pub(crate) fn is_singleton(&self) -> bool {
        matches!(self.count, Count::One | Count::Optional)
    }
}

/// A written containment sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Containment {
    pub subject: Vec<Name>,
    pub target: Name,
    pub at: Position,
}

/// A line inside a `with` block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Member {
    Field(Field),
    Unique(UniqueLine),
    Rule(Text),
    Unrecognized(Unrecognized),
}

/// A written field declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub optional: bool,
    pub unique: bool,
    pub name: Option<Name>,
    pub kind: FieldKind,
    pub with: bool,
    pub members: Vec<Member>,
    pub at: Position,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// A single value or member reference.
    Value { words: Vec<Name> },
    Collection {
        collection: Collection,
        words: Vec<Name>,
        singular: Option<Name>,
    },
    /// A field that defines classification values.
    Classification { type_name: Name, values: Vec<Name> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Set,
    Seq,
}

/// A written uniqueness line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UniqueLine {
    pub fields: Vec<Name>,
    pub at: Position,
}
