//! Messages for uniqueness lines and containment sentences.

use super::{Diagnostic, Kind, Position, error, warning};

pub fn unknown_unique_field(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::UnknownUniqueField,
        at,
        format!("The field `{name}` is outside this `unique` line's scope."),
        "Use a field of this block or, for a subset, a field of its set.",
    )
}

pub fn unique_singleton_line(at: Position) -> Diagnostic {
    error(
        Kind::UniqueSingletonLine,
        at,
        "A singleton cannot have a `unique` line in its own block.",
        "Remove the line. A singleton has at most one member.",
    )
}

pub fn repeated_unique_field(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::RepeatedUniqueField,
        at,
        format!("The field `{name}` appears more than once in this `unique` line."),
        "List each field once.",
    )
}

pub fn repeated_unique(at: Position) -> Diagnostic {
    error(
        Kind::RepeatedUnique,
        at,
        "These fields are already made unique in this block.",
        "Keep one `unique` line or modifier for these fields.",
    )
}

pub fn optional_unique_field(at: Position, name: &str) -> Diagnostic {
    warning(
        Kind::OptionalUniqueField,
        at,
        format!(
            "The field `{name}` is optional. Members without it never collide under this `unique` line."
        ),
        None,
    )
}

pub fn containment_subject_word_count(at: Position) -> Diagnostic {
    error(
        Kind::ContainmentSubjectWordCount,
        at,
        "A containment subject takes a member type and at most one qualifier.",
        "Write a subject such as `Trusted User`.",
    )
}

pub fn unknown_containment_member(at: Position, member: &str) -> Diagnostic {
    error(
        Kind::UnknownContainmentMember,
        at,
        format!("No set has member type `{member}`."),
        "Use the member type of a declared set or a parameter.",
    )
}

pub fn containment_set_name(
    at: Position,
    set: &str,
    member: &str,
    qualifier: Option<&str>,
    target: &str,
) -> Diagnostic {
    let subject = match qualifier {
        Some(qualifier) => format!("{qualifier} {member}"),
        None => member.into(),
    };
    error(
        Kind::ContainmentSetName,
        at,
        format!("`{set}` is a set name. A containment subject uses its member type `{member}`."),
        format!("Write the member type: `a {subject} is {target}`."),
    )
}

pub fn unknown_containment_subject(at: Position, qualifier: &str, member: &str) -> Diagnostic {
    error(
        Kind::UnknownContainmentSubject,
        at,
        format!("`{qualifier} {member}` does not name a known subset."),
        "Use a subset qualifier of the set whose member type follows it.",
    )
}

pub fn unknown_containment_target(at: Position, target: &str, set: &str) -> Diagnostic {
    error(
        Kind::UnknownContainmentTarget,
        at,
        format!("`{target}` does not name a subset of `{set}`."),
        "Use the qualifier of a subset of the subject's set.",
    )
}

pub fn self_containment(at: Position, qualifier: &str) -> Diagnostic {
    error(
        Kind::SelfContainment,
        at,
        format!("This sentence contains the `{qualifier}` subset within itself."),
        "Remove this sentence or use a different target subset.",
    )
}

pub fn repeated_containment(at: Position) -> Diagnostic {
    error(
        Kind::RepeatedContainment,
        at,
        "This containment sentence is already written.",
        "Remove the repeated sentence.",
    )
}

pub fn whole_set_containment(at: Position, set: &str, target: &str) -> Diagnostic {
    warning(
        Kind::WholeSetContainment,
        at,
        format!("This sentence forces every member of `{set}` into its `{target}` subset."),
        None,
    )
}

pub fn equal_containment_subsets(
    at: Position,
    subject: &str,
    target: &str,
    set: &str,
) -> Diagnostic {
    warning(
        Kind::EqualContainmentSubsets,
        at,
        format!(
            "These containment sentences make `{subject}` and `{target}` equal subsets of `{set}`."
        ),
        None,
    )
}
