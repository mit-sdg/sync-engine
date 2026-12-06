//! Resolves subset declarations and attaches blocks to classification stages.

use std::collections::{BTreeMap, HashSet};

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Schema, Subset, SubsetKind};
use crate::written::{Collection, Declaration, Name};

use super::classifications::Classifications;
use super::names::{Names, Scope};
use super::{Form, form};

pub(super) enum Unbound {
    TooManyWords,
    UnknownSet,
    RejectedSet,
    Duplicate(usize),
}

/// Tracks both written names and names resolved through a set's member type.
#[derive(Default)]
pub(super) struct Parents<'a> {
    written: HashSet<(&'a str, &'a str)>,
    resolved: HashSet<(usize, &'a str)>,
}

impl<'a> Parents<'a> {
    pub fn bind(
        &mut self,
        declaration: &'a Declaration,
        names: &Names<'_>,
        schema: &Schema,
    ) -> Result<(usize, &'a Name), Unbound> {
        let (set, qualifier, base) = parent(declaration, names, schema)?;
        if !self.written.insert((&qualifier.text, &base.text))
            || !self.resolved.insert((set, &qualifier.text))
        {
            return Err(Unbound::Duplicate(set));
        }
        Ok((set, qualifier))
    }
}

/// Classification collection needs the parent before it can create stages.
fn parent<'a>(
    declaration: &'a Declaration,
    names: &Names<'_>,
    schema: &Schema,
) -> Result<(usize, &'a Name, &'a Name), Unbound> {
    let [qualifier, base] = declaration.words.as_slice() else {
        return Err(Unbound::TooManyWords);
    };
    let collection = matches!(form(declaration), Form::Collection(_));
    if let Some(set) = schema.sets.iter().position(|set| {
        if collection {
            set.name == base.text
        } else {
            set.member == base.text
        }
    }) {
        Ok((set, qualifier, base))
    } else if names.rejected_sets.iter().any(|&(name, member)| {
        if collection {
            name == base.text
        } else {
            member == Some(base.text.as_str())
        }
    }) {
        Err(Unbound::RejectedSet)
    } else {
        Err(Unbound::UnknownSet)
    }
}

pub(super) fn check(
    names: &Names<'_>,
    classifications: &Classifications<'_>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<Position, usize> {
    let mut subsets: Vec<_> = classifications
        .stages
        .iter()
        .map(|stage| {
            let subset = Subset {
                qualifier: stage.value.text.clone(),
                set: schema.sets[stage.set].name.clone(),
                kind: SubsetKind::Stage {
                    classification: stage.classification.into(),
                },
                fields: Vec::new(),
                uniques: Vec::new(),
            };
            (stage.at, None, subset)
        })
        .collect();
    let mut parents = Parents::default();
    for block in &names.blocks {
        if !matches!(block.scope, Scope::Subset) {
            continue;
        }
        let declaration = block.declaration;
        let (set, qualifier) = match parents.bind(declaration, names, schema) {
            Ok(binding) => binding,
            Err(Unbound::TooManyWords) => {
                diagnostics.push(errors::subset_word_count(declaration.at));
                continue;
            }
            Err(Unbound::UnknownSet) => {
                let base = &declaration.words[1];
                diagnostics.push(errors::unknown_subset_set(
                    base.at,
                    &base.text,
                    matches!(form(declaration), Form::Collection(_)),
                ));
                continue;
            }
            Err(Unbound::RejectedSet) => continue,
            Err(Unbound::Duplicate(set)) => {
                let qualifier = &declaration.words[0];
                diagnostics.push(errors::duplicate_subset(
                    qualifier.at,
                    &qualifier.text,
                    &schema.sets[set].name,
                ));
                continue;
            }
        };
        let set = &schema.sets[set].name;
        if let Some((at, written, _)) = subsets
            .iter_mut()
            .find(|(_, _, subset)| subset.set == *set && subset.qualifier == qualifier.text)
        {
            if !matches!(form(declaration), Form::Collection(Collection::Set)) {
                diagnostics.push(errors::stage_declaration(
                    qualifier.at,
                    &qualifier.text,
                    set,
                ));
            }
            // The qualifier still identifies the stage, so the block can be checked.
            *at = (*at).min(declaration.at);
            *written = Some(declaration.at);
        } else {
            let kind = match form(declaration) {
                Form::Collection(collection) => SubsetKind::Plain { collection },
                Form::Singleton(count) => SubsetKind::Singleton { count },
            };
            let subset = Subset {
                qualifier: qualifier.text.clone(),
                set: set.clone(),
                kind,
                fields: Vec::new(),
                uniques: Vec::new(),
            };
            subsets.push((declaration.at, Some(declaration.at), subset));
        }
    }

    subsets.sort_by_key(|(at, _, _)| *at);
    let mut blocks = BTreeMap::new();
    for (_, written, subset) in subsets {
        if let Some(at) = written {
            blocks.insert(at, schema.subsets.len());
        }
        schema.subsets.push(subset);
    }
    blocks
}
