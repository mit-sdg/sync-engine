//! Warns about names that may have been read differently than intended.

use crate::errors::{self, Diagnostic, Position};
use crate::hints::one_edit_apart;
use crate::schema::{Declared, Owner, Schema, Set};
use crate::written::Name;

pub(super) fn subset(
    qualifier: &Name,
    base: &Name,
    parent: &Set,
    sets: &[Set],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(owner) = sets.iter().find(|owner| {
        owner.member == qualifier.text
            && (owner.name != parent.name || owner.owner == Owner::Parameter)
    }) {
        diagnostics.push(errors::accidental_subset(
            qualifier, &base.text, parent, owner,
        ));
    }
}

pub(super) fn field(at: Position, name: &str, diagnostics: &mut Vec<Diagnostic>) {
    if let Some(keyword) = ["optional", "unique"]
        .into_iter()
        .find(|keyword| one_edit_apart(name, keyword))
    {
        diagnostics.push(errors::keyword_like_field(at, name, keyword));
    }
}

pub(super) fn value_type(
    at: Position,
    name: &str,
    schema: &Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(set) = schema
        .sets
        .iter()
        .find(|set| set.declared == Declared::Written && set.name == name)
    {
        diagnostics.push(errors::value_type_is_set_name(at, set));
        return;
    }
    let y_stem = name.strip_suffix('y');
    if let Some(set) = schema.sets.iter().find(|set| {
        set.declared == Declared::Written
            && set.name.strip_suffix('s') == Some(&set.member)
            && (set.name.strip_suffix("es") == Some(name)
                || y_stem.is_some_and(|stem| set.name.strip_suffix("ies") == Some(stem)))
    }) {
        diagnostics.push(errors::implicit_set_singular(at, name, set));
        return;
    }
    // A one-letter difference often separates ordinary short names.
    if name.chars().count() < 5 {
        return;
    }
    // A parameter is also the member type of its written or implicit set.
    let mut known = schema
        .sets
        .iter()
        .map(|set| set.member.as_str())
        .chain(schema.classifications.iter().map(|ty| ty.name.as_str()));
    if let Some(known) =
        known.find(|known| known.chars().count() >= 5 && one_edit_apart(name, known))
    {
        diagnostics.push(errors::near_value_type(at, name, known));
    }
}

pub(super) struct PairField {
    pub set: String,
    pub name: String,
    pub at: Position,
}

pub(super) fn pair_fields(
    fields: Vec<PairField>,
    schema: &Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Check against the resolved element fields, including sets declared later.
    for field in fields {
        if let Some(set) = schema.sets.iter().find(|set| set.name == field.set)
            && set.fields.iter().any(|element| element.name == field.name)
        {
            diagnostics.push(errors::pair_field_shadows_element_field(
                field.at,
                &field.name,
                set,
            ));
        }
    }
}
