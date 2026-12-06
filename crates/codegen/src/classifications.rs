//! Finds which fields define stages and which just hold a classification value.

use spec::schema::{Field, Schema, Subset, SubsetKind, Type};

use crate::names::{Names, identifier};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scope<'a> {
    pub set: &'a str,
    pub within: Option<&'a str>,
}

impl Scope<'_> {
    pub(crate) fn stage_of(self, subset: &Subset, name: &str, field: &str) -> bool {
        subset.set == self.set
            && matches!(&subset.kind, SubsetKind::Stage { classification, field: defining_field, within }
                if classification == name && defining_field == field && within.as_deref() == self.within)
    }
}

pub(crate) struct Kind<'a> {
    pub ssf_name: &'a str,
    pub name: String,
    pub variants: Vec<(&'a str, String)>,
}

pub(crate) struct Stages<'a> {
    pub scope: Scope<'a>,
    pub field: &'a str,
    pub kind: &'a Kind<'a>,
    pub name: String,
}

pub(crate) fn kinds<'a>(schema: &'a Schema, names: &mut Names) -> Vec<Kind<'a>> {
    schema
        .classifications
        .iter()
        .map(|classification| {
            let mut variants = Names::default();
            Kind {
                ssf_name: &classification.name,
                name: names.claim(&classification.name),
                variants: classification
                    .values
                    .iter()
                    .map(|value| (value.as_str(), variants.claim(value)))
                    .collect(),
            }
        })
        .collect()
}

pub(crate) fn stages<'a>(
    schema: &'a Schema,
    kinds: &'a [Kind<'a>],
    names: &mut Names,
) -> Vec<Stages<'a>> {
    let mut stages = Vec::new();
    for set in &schema.sets {
        let scope = Scope {
            set: &set.name,
            within: None,
        };
        stages_in(
            schema,
            kinds,
            names,
            scope,
            set.member.as_deref().unwrap_or(&set.name),
            &set.fields,
            &mut stages,
        );
    }
    for subset in &schema.subsets {
        if let Some(set) = schema.sets.iter().find(|set| set.name == subset.set) {
            let member = set.member.as_deref().unwrap_or(&set.name);
            let owner = format!("{}{member}", subset.qualifier);
            let scope = Scope {
                set: &set.name,
                within: Some(&subset.qualifier),
            };
            stages_in(
                schema,
                kinds,
                names,
                scope,
                &owner,
                &subset.fields,
                &mut stages,
            );
        }
    }
    stages
}

fn stages_in<'a>(
    schema: &'a Schema,
    kinds: &'a [Kind<'a>],
    names: &mut Names,
    scope: Scope<'a>,
    owner: &str,
    fields: &'a [Field],
    stages: &mut Vec<Stages<'a>>,
) {
    for field in fields {
        if let Type::Classification(name) = &field.ty
            && let Some(kind) = kinds.iter().find(|kind| kind.ssf_name == name)
            && schema
                .subsets
                .iter()
                .any(|subset| scope.stage_of(subset, name, &field.name))
        {
            stages.push(Stages {
                scope,
                field: &field.name,
                kind,
                name: names.claim(&format!("{owner}{}", identifier(name))),
            });
        }
    }
}
