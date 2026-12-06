//! Warns about names that may have been read differently than intended.

use crate::errors::{self, Diagnostic, Position};
use crate::hints::one_edit_apart;
use crate::schema::{Declared, Owner, Schema, Set};
use crate::written::Name;

use super::names::Scope;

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
    if let Some(set) = schema.sets.iter().find(|set| set.name == name) {
        diagnostics.push(errors::value_type_is_set_name(at, set));
        return;
    }
    if let Some(set) = schema.sets.iter().find(|set| {
        set.declared == Declared::Written
            && set.name.strip_suffix('s') == Some(&set.member)
            && irregular_plural(&set.name, name)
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

fn irregular_plural(plural: &str, member: &str) -> bool {
    plural.strip_suffix("es") == Some(member)
        || member
            .strip_suffix('y')
            .is_some_and(|stem| plural.strip_suffix("ies") == Some(stem))
}

pub(super) fn parameter_plural(
    at: Position,
    plural: &str,
    schema: &Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> bool {
    let Some(parameter) = schema
        .parameters
        .iter()
        .find(|member| irregular_plural(plural, member))
    else {
        return false;
    };
    diagnostics.push(errors::parameter_plural(at, plural, parameter));
    true
}

pub(super) struct PairField {
    pub element: Scope,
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
        let mut scopes = std::iter::once(field.element).chain(field.element.ancestors(schema));
        if let Some((set, qualifier)) = scopes.find_map(|scope| {
            let (set, qualifier, fields) = match scope {
                Scope::Set(set) => {
                    let set = &schema.sets[set];
                    (&set.name, None, &set.fields)
                }
                Scope::Subset { subset, .. } => {
                    let subset = &schema.subsets[subset];
                    (&subset.set, Some(subset.qualifier.as_str()), &subset.fields)
                }
                Scope::Singleton(_) => return None,
            };
            fields
                .iter()
                .any(|element| element.name == field.name)
                .then_some((set, qualifier))
        }) {
            diagnostics.push(errors::pair_field_shadows_element_field(
                field.at,
                &field.name,
                set,
                qualifier,
            ));
        }
    }
}
