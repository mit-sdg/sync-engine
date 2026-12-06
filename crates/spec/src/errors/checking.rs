//! Messages for checking a concept.

use crate::schema::{Owner, Set};
use crate::written::{Collection, Name};

use super::{Diagnostic, Kind, Position, Severity, error};

fn check_error(kind: Kind, at: Position, message: String, hint: impl Into<String>) -> Diagnostic {
    error(kind, at, message, Some(hint.into()))
}

pub fn duplicate_parameter(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateParameter,
        at,
        format!("The parameter `{name}` appears more than once."),
        "List the parameter once in the concept header.",
    )
}

pub fn parameter_set_name(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::ParameterSetName,
        at,
        format!("The name `{name}` is reserved for a parameter's set."),
        "Use the parameter as the member type, or give this set a different name.",
    )
}

pub fn duplicate_declaration(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateDeclaration,
        at,
        format!("`{name}` is already declared."),
        "Merge the declarations or give this one a different name.",
    )
}

pub fn duplicate_member_type(at: Position, member: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateMemberType,
        at,
        format!("Another set already has member type `{member}`."),
        "Use one set for this member type, or give this set a different singular.",
    )
}

pub fn missing_set_singular(at: Position, name: &str, collection: Collection) -> Diagnostic {
    let collection = match collection {
        Collection::Set => "set",
        Collection::Seq => "seq",
    };
    check_error(
        Kind::MissingSetSingular,
        at,
        format!("The name `{name}` has no final `s` to remove."),
        format!("Write the member type in parentheses, as in `a {collection} of People (Person)`."),
    )
}

pub fn singleton_singular(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::SingletonSingular,
        at,
        format!("The singleton `{name}` cannot declare a singular."),
        "Remove the name in parentheses.",
    )
}

pub fn singleton_name_collision(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::SingletonNameCollision,
        at,
        format!("The singleton name `{name}` is already used by a set, member type, or parameter."),
        "Give the singleton a different name.",
    )
}

pub fn subset_word_count(at: Position) -> Diagnostic {
    error(
        Kind::SubsetWordCount, at,
        "A subset name takes one qualifier and one set or member name.",
        Some("Use one qualifier and write the relationship separately, as in `a Trusted User is Verified`.".into()),
    )
}

pub fn unknown_subset_set(at: Position, name: &str, collection: bool) -> Diagnostic {
    let (form, example) = if collection {
        ("set name", "a set of Verified Users")
    } else {
        ("member type", "an optional Featured User")
    };
    check_error(
        Kind::UnknownSubsetSet,
        at,
        format!("`{name}` is not a known {form} for this subset."),
        format!("Use the {form} of a declared set or a parameter's set, as in `{example}`."),
    )
}

pub fn duplicate_subset(at: Position, qualifier: &str, set: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateSubset,
        at,
        format!("The subset `{qualifier} {set}` is already declared."),
        "Merge the declarations or choose a different qualifier.",
    )
}

pub fn stage_declaration(at: Position, qualifier: &str, set: &str) -> Diagnostic {
    check_error(
        Kind::StageDeclaration,
        at,
        format!("`{qualifier}` is a classification value, so its stage must be declared as a set."),
        format!(
            "Write `a set of {qualifier} {set}` to add fields to the stage, or choose a different qualifier."
        ),
    )
}

pub fn duplicate_field(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::DuplicateField,
        at,
        format!("The field name `{name}` is already used in this block's scope."),
        "Give this field a different name, or remove the repeated field.",
    )
}

pub fn field_type_word_count(at: Position) -> Diagnostic {
    error(
        Kind::FieldTypeWordCount,
        at,
        "A field type can have at most two words.",
        Some(
            "Use one type name or a qualifier followed by a member type, as in `a Verified User`."
                .into(),
        ),
    )
}

pub fn singleton_field_type(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::SingletonFieldType,
        at,
        format!("A field cannot hold the singleton `{name}`."),
        "Use a value type or the member type of a set.",
    )
}

pub fn unknown_subset_member(at: Position, qualifier: &str, member: &str) -> Diagnostic {
    check_error(
        Kind::UnknownSubsetMember,
        at,
        format!("`{qualifier} {member}` does not name a member of a known subset."),
        format!(
            "Declare that subset, or use `{member}` if the field need not require membership in it."
        ),
    )
}

pub fn missing_collection_singular(at: Position, plural: &str) -> Diagnostic {
    check_error(
        Kind::MissingCollectionSingular,
        at,
        format!("The collection field type `{plural}` has no final `s` to remove."),
        "Write the element type in parentheses, as in `a set of People (Person)`.",
    )
}

pub fn optional_collection(at: Position) -> Diagnostic {
    error(
        Kind::OptionalCollection,
        at,
        "A collection field cannot be optional.",
        Some("Remove `optional`. An empty collection already means there are no elements.".into()),
    )
}

pub fn unique_collection(at: Position) -> Diagnostic {
    error(
        Kind::UniqueCollection, at,
        "A collection field cannot be unique.",
        Some("Put the field on the element's side (`a set of Learners with an optional Team`), or use a membership set with `a unique Learner`.".into()),
    )
}

pub fn unique_singleton_field(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::UniqueSingletonField,
        at,
        format!("The singleton's field `{name}` cannot be unique."),
        "Remove `unique` from the field.",
    )
}

pub fn classification_values_differ(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::ClassificationValuesDiffer,
        at,
        format!("The classification type `{name}` already has different values."),
        "Use the same values or give this classification type another name.",
    )
}

pub fn repeated_classification_value(at: Position, name: &str, value: &str) -> Diagnostic {
    check_error(
        Kind::RepeatedClassificationValue,
        at,
        format!("The classification `{name}` lists `{value}` more than once."),
        "List each value once.",
    )
}

pub fn shared_stage_value(at: Position, value: &str, set: &str) -> Diagnostic {
    check_error(
        Kind::SharedStageValue,
        at,
        format!("Another classification already defines the stage `{value} {set}`."),
        "Give the shared value a different name in one of the classifications.",
    )
}

pub fn subset_singular(at: Position) -> Diagnostic {
    error(
        Kind::SubsetSingular,
        at,
        "A subset declaration cannot specify a singular.",
        Some(
            "Remove the name in parentheses. The parent set already defines the member type."
                .into(),
        ),
    )
}

pub fn named_collection_singular(at: Position) -> Diagnostic {
    error(
        Kind::NamedCollectionSingular,
        at,
        "A collection field with a written name cannot specify a singular in parentheses.",
        Some("Remove the name in parentheses and write the element type after `of`.".into()),
    )
}

pub fn seq_field_block(at: Position) -> Diagnostic {
    error(
        Kind::SeqFieldBlock,
        at,
        "Only set fields can have a `with` block.",
        Some("Fields on a seq field are not available yet. To record facts per position, declare an entry set such as `a seq of Lines with` and put the fields there.".into()),
    )
}

// Checking: uniqueness and containment

pub fn unknown_unique_field(at: Position, name: &str) -> Diagnostic {
    check_error(
        Kind::UnknownUniqueField,
        at,
        format!("The field `{name}` is outside this `unique` line's scope."),
        "Use a field of this block or, for a subset, a field of its set.",
    )
}

pub fn unique_singleton_line(at: Position) -> Diagnostic {
    check_error(
        Kind::UniqueSingletonLine,
        at,
        "A singleton cannot have a `unique` line in its own block.".into(),
        "Remove the line. A singleton has at most one member.",
    )
}

pub fn optional_unique_field(at: Position, name: &str) -> Diagnostic {
    warning(
        Kind::OptionalUniqueField,
        at,
        format!(
            "The field `{name}` is optional. Members without it never collide under this `unique` line."
        ),
    )
}

pub fn containment_subject_word_count(at: Position) -> Diagnostic {
    check_error(
        Kind::ContainmentSubjectWordCount,
        at,
        "A containment subject takes a member type and at most one qualifier.".into(),
        "Write a subject such as `Trusted User`.",
    )
}

pub fn unknown_containment_member(at: Position, member: &str) -> Diagnostic {
    check_error(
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
    check_error(
        Kind::ContainmentSetName,
        at,
        format!("`{set}` is a set name. A containment subject uses its member type `{member}`."),
        format!("Write the member type: `a {subject} is {target}`."),
    )
}

pub fn unknown_containment_subject(at: Position, qualifier: &str, member: &str) -> Diagnostic {
    check_error(
        Kind::UnknownContainmentSubject,
        at,
        format!("`{qualifier} {member}` does not name a known subset."),
        "Use a subset qualifier of the set whose member type follows it.",
    )
}

pub fn unknown_containment_target(at: Position, target: &str, set: &str) -> Diagnostic {
    check_error(
        Kind::UnknownContainmentTarget,
        at,
        format!("`{target}` does not name a subset of `{set}`."),
        "Use the qualifier of a subset of the subject's set.",
    )
}

pub fn whole_set_containment(at: Position, set: &str, target: &str) -> Diagnostic {
    warning(
        Kind::WholeSetContainment,
        at,
        format!("This sentence forces every member of `{set}` into its `{target}` subset."),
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
    )
}

fn warning(kind: Kind, at: Position, message: String) -> Diagnostic {
    Diagnostic {
        kind,
        severity: Severity::Warning,
        at,
        message,
        hint: None,
    }
}

// Checking: near misses

fn near_miss(kind: Kind, at: Position, message: String, hint: String) -> Diagnostic {
    Diagnostic {
        kind,
        severity: Severity::Warning,
        at,
        message,
        hint: Some(hint),
    }
}

pub fn accidental_subset(qualifier: &Name, base: &str, parent: &Set, owner: &Set) -> Diagnostic {
    let qualifier_text = &qualifier.text;
    let parent = &parent.name;
    let owner_name = &owner.name;
    let owner_collection = match owner.collection {
        Collection::Set => "set",
        Collection::Seq => "seq",
    };
    let role = match owner.owner {
        Owner::Concept => format!("the member type of `{owner_name}`"),
        Owner::Parameter => "a parameter".into(),
    };
    near_miss(
        Kind::AccidentalSubset,
        qualifier.at,
        format!(
            "`{qualifier_text} {base}` declares a subset of `{parent}`. The qualifier `{qualifier_text}` is also {role}."
        ),
        format!(
            "To record an amount for each pair, use a set field with a `with` block.\n    a {owner_collection} of {owner_name} with\n      a set of {parent} with\n        an Amount\n  For a new type, write its name as one word, such as `{qualifier_text}{base}`."
        ),
    )
}

pub fn keyword_like_field(at: Position, name: &str, keyword: &str) -> Diagnostic {
    near_miss(
        Kind::KeywordLikeField,
        at,
        format!("`{name}` is read as a field name."),
        format!("Did you mean the keyword `{keyword}`?"),
    )
}

pub fn near_value_type(at: Position, name: &str, known: &str) -> Diagnostic {
    near_miss(
        Kind::NearValueType,
        at,
        format!("`{name}` is read as a value type."),
        format!("Did you mean `{known}`?"),
    )
}

pub fn implicit_set_singular(at: Position, name: &str, set: &Set) -> Diagnostic {
    let plural = &set.name;
    let collection = match set.collection {
        Collection::Set => "set",
        Collection::Seq => "seq",
    };
    near_miss(
        Kind::ImplicitSetSingular,
        at,
        format!(
            "`{name}` is read as a value type. The member type of `{plural}` is `{}`.",
            set.member
        ),
        format!(
            "If you meant a member of `{plural}`, write `a {collection} of {plural} ({name})`."
        ),
    )
}
