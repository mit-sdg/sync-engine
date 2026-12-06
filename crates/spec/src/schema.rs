//! The checked meaning of a concept's state.

use crate::written::Collection;

/// What a concept's state means, with every name resolved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schema {
    pub concept: String,
    pub parameters: Vec<String>,
    pub sets: Vec<Set>,
    pub singletons: Vec<Singleton>,
    /// Declared subsets in source order, then undeclared stages in source order.
    pub subsets: Vec<Subset>,
    pub classifications: Vec<ClassificationType>,
    pub containments: Vec<ContainmentRule>,
    /// Value types in order of first use across sets, singletons, and subsets.
    /// Each block visits its fields in order, including collection elements and
    /// their `with` fields. The implementation must define each value type.
    pub value_types: Vec<String>,
    /// The text of `Rule:` lines.
    pub rules: Vec<String>,
}

/// A top-level set or seq, or the implicit set of a parameter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    pub name: String,
    /// The member type, or `None` if the declaration needs an explicit singular.
    pub member: Option<String>,
    pub collection: Collection,
    pub owner: Owner,
    pub declared: Declared,
    pub fields: Vec<Field>,
    pub uniques: Vec<Unique>,
}

/// Where a set's member identities come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    /// The concept creates the members' identities.
    Concept,
    /// The members come from outside, through a parameter.
    Parameter,
}

/// Whether a set has an explicit declaration in the state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declared {
    Written,
    /// A parameter's set that the state never declares.
    Implicit,
}

/// `a Limits with …` or `an optional Terms with …`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Singleton {
    pub name: String,
    pub count: SingletonCount,
    pub fields: Vec<Field>,
}

/// How many members a singleton or singleton subset may have.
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
    /// Fields only members of this subset have (stage fields included).
    pub fields: Vec<Field>,
    /// Uniqueness scoped to this subset.
    pub uniques: Vec<Unique>,
}

/// How membership in a subset is defined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubsetKind {
    /// `a set of Flagged Notes`, `a seq of Pinned Reviews`.
    Plain { collection: Collection },
    /// `a Root Folder`, `an optional Featured Item`.
    Singleton { count: SingletonCount },
    /// A value of a classification, such as `Published Items` from `Status`.
    Stage {
        classification: String,
        /// The field whose `is` line defines this stage.
        field: String,
        /// The enclosing subset's qualifier, if the classification is on a subset.
        within: Option<String>,
    },
}

/// A named field with a resolved type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub ty: Type,
    pub optional: bool,
}

/// The values a field may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    /// An opaque value type, defined by the implementation.
    Value(String),
    /// A member of a set, such as `an Author` or `a Category`.
    Member { set: String },
    /// A member of a subset, such as `a Verified User` or `a Resolved Note`.
    SubsetMember { set: String, qualifier: String },
    /// `a Status is …`; the values are in [`Schema::classifications`].
    Classification(String),
    /// `a set of Tags`, `an items seq of Item`, or `a set of Parts with …`.
    Collection {
        collection: Collection,
        element: Box<Type>,
        /// Fields of each (owner, element) pair, from a `with` block.
        fields: Vec<Field>,
        /// Uniqueness within one owner.
        uniques: Vec<Unique>,
    },
}

/// No two members in scope share these fields' values.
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

/// `a Trusted User is Verified`: every member of the subject subset is in the target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainmentRule {
    pub set: String,
    /// `None` means the subject is the whole set, as in `a User is Verified`.
    pub subject: Option<String>,
    pub target: String,
}
