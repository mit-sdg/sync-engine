//! Warns about names that may have been read differently than intended.

use std::collections::{BTreeMap, HashSet};

use crate::errors::{self, Diagnostic, Position};
use crate::hints::one_edit_apart;
use crate::schema::{Field, Owner, Schema, Set, Type};
use crate::written::{FieldKind, Member};

use super::fields;
use super::names::{Names, Scope};

pub(super) fn check(
    names: &Names<'_>,
    subsets: &BTreeMap<Position, usize>,
    schema: &Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let sets_without_singular = names
        .blocks
        .iter()
        .filter_map(|block| match block.scope {
            Scope::Set(index) if block.declaration.singular.is_none() => Some(&schema.sets[index]),
            _ => None,
        })
        .collect();
    let mut warnings = Warnings {
        schema,
        sets_without_singular,
        seen_values: HashSet::new(),
        diagnostics,
    };
    for block in &names.blocks {
        let declaration = block.declaration;
        let fields = match block.scope {
            Scope::Set(index) => &schema.sets[index].fields,
            Scope::Singleton(index) => &schema.singletons[index].fields,
            Scope::Subset { set, qualifier } => {
                if let [_, base] = declaration.words.as_slice()
                    && let Some(owner) =
                        schema.sets.iter().enumerate().find_map(|(index, owner)| {
                            (owner.member == qualifier.text
                                && (index != set || owner.owner == Owner::Parameter))
                                .then_some(owner)
                        })
                {
                    warnings.diagnostics.push(errors::accidental_subset(
                        qualifier,
                        &base.text,
                        &schema.sets[set],
                        owner,
                    ));
                }
                let Some(&index) = subsets.get(&declaration.at) else {
                    continue;
                };
                &schema.subsets[index].fields
            }
            Scope::DuplicateSubset(_) => continue,
        };
        warnings.check_fields(&declaration.members, fields);
    }
}

struct Warnings<'schema, 'diagnostics> {
    schema: &'schema Schema,
    sets_without_singular: Vec<&'schema Set>,
    seen_values: HashSet<&'schema str>,
    diagnostics: &'diagnostics mut Vec<Diagnostic>,
}

impl<'schema> Warnings<'schema, '_> {
    fn check_fields(&mut self, members: &[Member], fields: &'schema [Field]) {
        // Each block keeps its accepted fields in source order with unique names.
        // Match them back to the written lines without rechecking types or scope.
        let mut fields = fields.iter().peekable();
        for member in members {
            let Some(name) = fields::name(member) else {
                continue;
            };
            let Some(field) = fields.next_if(|field| field.name == name) else {
                continue;
            };
            match member {
                Member::Field(written) => {
                    let (FieldKind::Value { words } | FieldKind::Collection { words, .. }) =
                        &written.kind;
                    if let Some(name) = written.name.as_ref().or_else(|| words.first()) {
                        self.check_keyword(name.at, &field.name);
                    }
                    match &field.ty {
                        Type::Value(name) => self.check_value(written.at, name),
                        Type::Collection {
                            element, fields, ..
                        } => {
                            if let Type::Value(name) = element.as_ref() {
                                self.check_value(written.at, name);
                            }
                            self.check_fields(&written.members, fields);
                        }
                        _ => {}
                    }
                }
                Member::Classification(written) => {
                    let name = written.name.as_ref().unwrap_or(&written.type_name);
                    self.check_keyword(name.at, &field.name);
                }
                _ => {}
            }
        }
    }

    fn check_keyword(&mut self, at: Position, name: &str) {
        if let Some(keyword) = ["optional", "unique"]
            .into_iter()
            .find(|keyword| one_edit_apart(name, keyword))
        {
            self.diagnostics
                .push(errors::keyword_like_field(at, name, keyword));
        }
    }

    fn check_value(&mut self, at: Position, name: &'schema str) {
        if !self.seen_values.insert(name) {
            return;
        }
        let mut letters = name.chars();
        letters.next_back();
        let stem = letters.as_str();
        if !stem.is_empty()
            && let Some(set) = self
                .sets_without_singular
                .iter()
                .find(|set| set.name.starts_with(stem))
        {
            self.diagnostics
                .push(errors::implicit_set_singular(at, name, set));
            return;
        }
        // A one-letter difference often separates ordinary short names.
        if name.chars().count() < 5 {
            return;
        }
        // A parameter is also the member type of its written or implicit set.
        let mut known = self
            .schema
            .sets
            .iter()
            .map(|set| set.member.as_str())
            .chain(
                self.schema
                    .classifications
                    .iter()
                    .map(|ty| ty.name.as_str()),
            );
        if let Some(known) =
            known.find(|known| known.chars().count() >= 5 && one_edit_apart(name, known))
        {
            self.diagnostics
                .push(errors::near_value_type(at, name, known));
        }
    }
}
