//! Messages for checking a concept.

use crate::schema::{Owner, Set};
use crate::written::{Collection, Name};

use super::{Diagnostic, Kind, Position, error, warning};

pub fn duplicate_parameter(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::DuplicateParameter,
        at,
        format!("The parameter `{name}` appears more than once."),
        Some("List the parameter once in the concept header.".into()),
    )
}

pub fn parameter_set_name(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::ParameterSetName,
        at,
        format!("The name `{name}` is reserved for a parameter's set."),
        Some("Use the parameter as the member type, or give this set a different name.".into()),
    )
}

pub fn duplicate_declaration(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::DuplicateDeclaration,
        at,
        format!("`{name}` is already declared."),
        Some("Merge the declarations or give this one a different name.".into()),
    )
}

pub fn duplicate_member_type(at: Position, member: &str) -> Diagnostic {
    error(
        Kind::DuplicateMemberType,
        at,
        format!("Another set already has member type `{member}`."),
        Some("Use one set for this member type, or give this set a different singular.".into()),
    )
}

pub fn missing_set_singular(at: Position, name: &str, collection: Collection) -> Diagnostic {
    let collection = collection_keyword(collection);
    error(
        Kind::MissingSetSingular,
        at,
        format!("The name `{name}` has no final `s` to remove."),
        Some(format!(
            "Write the member type in parentheses, as in `a {collection} of People (Person)`."
        )),
    )
}

pub fn singleton_singular(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::SingletonSingular,
        at,
        format!("The singleton `{name}` cannot declare a singular."),
        Some("Remove the name in parentheses.".into()),
    )
}

pub fn singleton_name_collision(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::SingletonNameCollision,
        at,
        format!("The singleton name `{name}` is already used by a set, member type, or parameter."),
        Some("Give the singleton a different name.".into()),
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
    error(
        Kind::UnknownSubsetSet,
        at,
        format!("`{name}` is not a known {form} for this subset."),
        Some(format!(
            "Use the {form} of a declared set or a parameter's set, as in `{example}`."
        )),
    )
}

pub fn duplicate_subset(at: Position, qualifier: &str, set: &str) -> Diagnostic {
    error(
        Kind::DuplicateSubset,
        at,
        format!("The subset `{qualifier} {set}` is already declared."),
        Some("Merge the declarations or choose a different qualifier.".into()),
    )
}

pub fn stage_declaration(at: Position, qualifier: &str, set: &str) -> Diagnostic {
    error(
        Kind::StageDeclaration,
        at,
        format!("`{qualifier}` is a classification value, so its stage must be declared as a set."),
        Some(format!(
            "Write `a set of {qualifier} {set}` to add fields to the stage, or choose a different qualifier."
        )),
    )
}

pub fn duplicate_field(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::DuplicateField,
        at,
        format!("The field name `{name}` is already used in this block's scope."),
        Some("Give this field a different name, or remove the repeated field.".into()),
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
    error(
        Kind::SingletonFieldType,
        at,
        format!("A field cannot hold the singleton `{name}`."),
        Some("Use a value type or the member type of a set.".into()),
    )
}

pub fn unknown_subset_member(at: Position, qualifier: &str, member: &str) -> Diagnostic {
    error(
        Kind::UnknownSubsetMember,
        at,
        format!("`{qualifier} {member}` does not name a member of a known subset."),
        Some(format!(
            "Declare that subset, or use `{member}` if the field need not require membership in it."
        )),
    )
}

pub fn missing_collection_singular(at: Position, plural: &str) -> Diagnostic {
    error(
        Kind::MissingCollectionSingular,
        at,
        format!("The collection field type `{plural}` has no final `s` to remove."),
        Some("Write the element type in parentheses, as in `a set of People (Person)`.".into()),
    )
}

pub fn collection_singular_mismatch(at: Position, set: &str, member: &str) -> Diagnostic {
    error(
        Kind::CollectionSingularMismatch,
        at,
        format!("The member type of `{set}` is `{member}`."),
        Some(format!("Use `({member})` or omit the name in parentheses.")),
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
    error(
        Kind::UniqueSingletonField,
        at,
        format!("The singleton's field `{name}` cannot be unique."),
        Some("Remove `unique` from the field.".into()),
    )
}

pub fn classification_type_collision(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::ClassificationTypeCollision,
        at,
        format!(
            "The classification type `{name}` is already used by a member type, parameter, or singleton."
        ),
        Some("Give the classification type a different name.".into()),
    )
}

pub fn classification_values_differ(at: Position, name: &str) -> Diagnostic {
    error(
        Kind::ClassificationValuesDiffer,
        at,
        format!("The classification type `{name}` already has different values."),
        Some("Use the same values or give this classification type another name.".into()),
    )
}

pub fn repeated_classification_value(at: Position, name: &str, value: &str) -> Diagnostic {
    error(
        Kind::RepeatedClassificationValue,
        at,
        format!("The classification `{name}` lists `{value}` more than once."),
        Some("List each value once.".into()),
    )
}

pub fn shared_stage_value(at: Position, value: &str, set: &str) -> Diagnostic {
    error(
        Kind::SharedStageValue,
        at,
        format!("Another classification already defines the stage `{value} {set}`."),
        Some("Give the shared value a different name in one of the classifications.".into()),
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

pub fn accidental_subset(qualifier: &Name, base: &str, parent: &Set, owner: &Set) -> Diagnostic {
    let qualifier_text = &qualifier.text;
    let parent = &parent.name;
    let owner_name = &owner.name;
    let owner_collection = collection_keyword(owner.collection);
    let role = match owner.owner {
        Owner::Concept => format!("the member type of `{owner_name}`"),
        Owner::Parameter => "a parameter".into(),
    };
    warning(
        Kind::AccidentalSubset,
        qualifier.at,
        format!(
            "`{qualifier_text} {base}` declares a subset of `{parent}`. The qualifier `{qualifier_text}` is also {role}."
        ),
        Some(format!(
            "To record an amount for each pair, use a set field with a `with` block.\n    a {owner_collection} of {owner_name} with\n      a set of {parent} with\n        an Amount\n  For a new type, write its name as one word, such as `{qualifier_text}{base}`."
        )),
    )
}

pub fn keyword_like_field(at: Position, name: &str, keyword: &str) -> Diagnostic {
    warning(
        Kind::KeywordLikeField,
        at,
        format!("`{name}` is read as a field name."),
        Some(format!("Did you mean the keyword `{keyword}`?")),
    )
}

pub fn near_value_type(at: Position, name: &str, known: &str) -> Diagnostic {
    warning(
        Kind::NearValueType,
        at,
        format!("`{name}` is read as a value type."),
        Some(format!("Did you mean `{known}`?")),
    )
}

pub fn implicit_set_singular(at: Position, name: &str, set: &Set) -> Diagnostic {
    let plural = &set.name;
    let collection = collection_keyword(set.collection);
    warning(
        Kind::ImplicitSetSingular,
        at,
        format!(
            "`{name}` is read as a value type. The member type of `{plural}` is `{}`.",
            set.member
        ),
        Some(format!(
            "If you meant a member of `{plural}`, write `a {collection} of {plural} ({name})`."
        )),
    )
}

fn collection_keyword(collection: Collection) -> &'static str {
    match collection {
        Collection::Set => "set",
        Collection::Seq => "seq",
    }
}
