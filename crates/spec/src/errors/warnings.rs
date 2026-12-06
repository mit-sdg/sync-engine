//! Warnings for valid names that may read differently than intended.

use crate::schema::{Owner, Set};
use crate::written::Name;

use super::checking::collection_keyword;
use super::{Diagnostic, Kind, Position, warning};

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

pub fn parameter_plural(at: Position, plural: &str, parameter: &str) -> Diagnostic {
    warning(
        Kind::ImplicitParameterSingular,
        at,
        format!("`{plural}` does not use the parameter `{parameter}` as its member type."),
        Some(format!(
            "To use `{parameter}`, write `{plural} ({parameter})`."
        )),
    )
}

pub fn pair_field_shadows_element_field(
    at: Position,
    name: &str,
    set: &str,
    qualifier: Option<&str>,
) -> Diagnostic {
    let owner = qualifier.map_or_else(|| set.into(), |qualifier| format!("{qualifier} {set}"));
    warning(
        Kind::PairFieldShadowsElementField,
        at,
        format!("The pair field `{name}` has the same name as a field on `{owner}`."),
        Some("Give the pair field a different name to distinguish the two fields.".into()),
    )
}

pub fn value_type_is_set_name(at: Position, set: &Set) -> Diagnostic {
    warning(
        Kind::ValueTypeIsSetName,
        at,
        format!(
            "`{}` is read as a value type and is also the name of a set.",
            set.name
        ),
        Some(format!(
            "Write `{}` for a member of `{}`.",
            set.member, set.name
        )),
    )
}
