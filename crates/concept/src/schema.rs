//! The checked meaning of a concept.

use crate::written::{Collection, Count, QueryShape};

/// The resolved concept schema.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schema {
    pub concept: String,
    pub parameters: Vec<String>,
    pub sets: Vec<Set>,
    pub singletons: Vec<Singleton>,
    /// Declared subsets followed by undeclared stages.
    pub subsets: Vec<Subset>,
    pub classifications: Vec<ClassificationType>,
    pub containments: Vec<ContainmentRule>,
    /// Value types in first-use order.
    pub value_types: Vec<String>,
    pub rules: Vec<String>,
    pub actions: Vec<Action>,
    pub queries: Vec<Query>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub name: String,
    pub inputs: Vec<Part>,
    pub outputs: Vec<Part>,
    pub refusals: Vec<Refusal>,
    pub prose: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub name: String,
    pub inputs: Vec<Part>,
    pub shape: QueryShape,
    pub outputs: Vec<Part>,
    pub prose: Vec<String>,
}

/// A checked input or output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub count: Count,
    /// The resolved type of one value, even when the part is a collection.
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: String,
    pub when: Option<String>,
}

/// A top-level collection of members.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    pub name: String,
    /// The singular member type.
    pub member: Option<String>,
    pub collection: Collection,
    pub owner: Owner,
    pub declared: Declared,
    pub fields: Vec<Field>,
    pub uniques: Vec<Unique>,
}

/// The source of a set's member identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    Concept,
    Parameter,
}

/// Whether a set has an explicit declaration in the state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declared {
    Written,
    Implicit,
}

/// A top-level singleton.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Singleton {
    pub name: String,
    pub count: SingletonCount,
    pub fields: Vec<Field>,
}

/// The count of a singleton or singleton subset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SingletonCount {
    Exactly,
    AtMost,
}

/// A subset of a top-level set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subset {
    pub qualifier: String,
    pub set: String,
    pub kind: SubsetKind,
    pub fields: Vec<Field>,
    pub uniques: Vec<Unique>,
}

/// The basis of subset membership.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubsetKind {
    /// Membership stored in a set or seq.
    Plain { collection: Collection },
    /// Membership stored in a singleton slot.
    Singleton { count: SingletonCount },
    Stage {
        classification: String,
        /// The defining classification field.
        field: String,
        /// The enclosing subset's qualifier.
        within: Option<String>,
    },
}

/// A checked field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub ty: Type,
    pub optional: bool,
}

/// A resolved field type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    /// An opaque value type.
    Value(String),
    /// A reference to a set member.
    Member { set: String },
    /// A reference restricted to a subset.
    SubsetMember { set: String, qualifier: String },
    /// A value of a classification.
    Classification(String),
    Collection {
        collection: Collection,
        element: Box<Type>,
        /// Fields on each owner–element pair.
        fields: Vec<Field>,
        /// Uniqueness within one owner.
        uniques: Vec<Unique>,
    },
}

/// Fields that together form a unique key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unique {
    pub fields: Vec<String>,
}

/// A classification type and its possible values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassificationType {
    pub name: String,
    pub values: Vec<String>,
}

/// A subset containment rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainmentRule {
    pub set: String,
    /// The subject qualifier, absent for the whole set.
    pub subject: Option<String>,
    pub target: String,
}
