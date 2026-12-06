//! "What was written": a concept as its author wrote it, with positions, before
//! any checking. The checked schema is a separate type and is never made by
//! changing this one.

use crate::Position;

/// A name normalized to NFC, and its position in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub at: Position,
}

/// Text kept as written: purpose and principle, and actions and queries until
/// their syntax is designed, as well as `Rule:` lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub text: String,
    pub at: Position,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unrecognized<T> {
    pub text: Text,
    /// Possible readings from one small edit, or a reading that did not fit.
    pub readings: Vec<T>,
    /// The lines under a rejected opener, kept even when they have no owner.
    pub members: Vec<Member>,
}

impl Unrecognized<Member> {
    pub(crate) fn block(&self) -> &[Member] {
        // An opener that has no possible owner leaves its members as syntax only.
        if self.readings.iter().any(|member| {
            matches!(
                member,
                Member::Field(Field {
                    kind: FieldKind::Collection {
                        collection: Collection::Set,
                        ..
                    },
                    ..
                }) | Member::Field(Field { with: true, .. })
            )
        }) {
            &self.members
        } else {
            &[]
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Concept {
    pub name: Name,
    pub parameters: Vec<Name>,
    pub purpose: Text,
    pub principle: Text,
    pub state: Vec<TopLevel>,
    pub actions: Text,
    pub queries: Option<Text>,
}

/// A line directly under `state`, with the block under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TopLevel {
    Declaration(Declaration),
    Containment(Containment),
    Rule(Text),
    Unrecognized(Unrecognized<TopLevel>),
}

/// How many members a top-level declaration has: the words before its name.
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

/// `a set of Published Items with`, `an optional Featured Item`, `a Limits with`.
///
/// Whether it declares a set or a subset depends on how many words its name
/// has, which the checker decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub count: Count,
    pub words: Vec<Name>,
    /// The member type written out, as in `a set of Categories (Category)`.
    pub singular: Option<Name>,
    pub with: bool,
    pub members: Vec<Member>,
    pub at: Position,
}

impl Declaration {
    pub(crate) fn is_singleton(&self) -> bool {
        matches!(self.count, Count::One | Count::Optional) && self.words.len() == 1
    }
}

/// `a Trusted User is Verified`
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
    Unrecognized(Unrecognized<Member>),
}

/// `a Title`, `a publishedAt Time`, `an optional unique Phone`, `a set of Tags`,
/// `an items seq of Item`, `a set of Parts with`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub optional: bool,
    pub unique: bool,
    /// The field name, when written; otherwise it comes from the type.
    pub name: Option<Name>,
    pub kind: FieldKind,
    /// Only a set or seq field can end in `with`.
    pub with: bool,
    pub members: Vec<Member>,
    pub at: Position,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// One value or member: `a Title`, `a Verified User`.
    Value { words: Vec<Name> },
    /// Several: `a set of Tags`, `an items seq of Item`.
    Collection {
        collection: Collection,
        words: Vec<Name>,
        singular: Option<Name>,
    },
    /// `a Status is Draft, Published, or Archived`
    Classification { type_name: Name, values: Vec<Name> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Set,
    Seq,
}

/// `unique item and voter`, `unique person, target, and kind`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UniqueLine {
    pub fields: Vec<Name>,
    pub at: Position,
}
