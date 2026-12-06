//! Binds stage qualifiers and establishes the field scopes that they inherit.

use std::collections::HashSet;

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Schema, Subset, SubsetKind};
use crate::written::{Count, Name};

use super::names::Names;
use super::resolve::{BlockId, Resolver, SetName};

#[derive(Default)]
pub(super) struct RecoveryLinks(Vec<(Position, BlockId, BlockId)>);

impl RecoveryLinks {
    pub fn failed(
        &mut self,
        owner: &BlockId,
        values: &[Name],
        origin: Position,
        resolver: &mut Resolver,
    ) {
        let (BlockId::Set(set) | BlockId::Subset(set, _)) = owner else {
            return;
        };
        for value in values {
            resolver.fail_qualifier(set.clone(), value.text.clone(), origin);
            if matches!(owner, BlockId::Subset(..)) {
                self.0.push((
                    origin,
                    BlockId::Subset(set.clone(), value.text.clone()),
                    owner.clone(),
                ));
            }
        }
    }

    pub fn finish(mut self, names: &Names<'_>, resolver: &mut Resolver, schema: &Schema) {
        self.0.sort_by_key(|(at, _, _)| *at);
        for (_, stage, owner) in self.0 {
            // A recognized stage already has a definitive enclosing block.
            if let BlockId::Subset(set, qualifier) = &stage
                && let Some(index) = resolver.qualifier(set, qualifier).found()
                && matches!(schema.subsets[index].kind, SubsetKind::Stage { .. })
            {
                continue;
            }
            if !resolver.would_cycle(&stage, &owner) {
                resolver.link_stage(stage, owner);
            }
        }
        resolver.finish_stages(
            schema
                .subsets
                .iter()
                .map(|subset| {
                    BlockId::Subset(
                        SetName::Written(subset.set.clone()),
                        subset.qualifier.clone(),
                    )
                })
                .chain(
                    names
                        .blocks
                        .iter()
                        .filter(|block| block.scope.is_none())
                        .filter_map(|block| block.domain.clone()),
                ),
        );
        for block in &names.blocks {
            if block.scope.is_none()
                && let Some(domain) = &block.domain
            {
                resolver.inherit_scope(block.id(), domain);
            }
        }
    }
}

pub(super) fn bind(
    owner: &BlockId,
    values: &[Name],
    classification: &str,
    resolver: &mut Resolver,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let (BlockId::Set(set) | BlockId::Subset(set, _)) = owner else {
        return;
    };
    let SetName::Written(set_name) = set else {
        return;
    };
    let within = match owner {
        BlockId::Subset(_, qualifier) => Some(qualifier.clone()),
        _ => None,
    };
    let mut shared = None;
    let mut seen = HashSet::new();
    for value in values.iter().filter(|value| seen.insert(&value.text)) {
        let stage = BlockId::Subset(set.clone(), value.text.clone());
        let kind = SubsetKind::Stage {
            classification: classification.into(),
            within: within.clone(),
        };
        if let Some(index) = resolver.qualifier(set, &value.text).found() {
            if *owner == stage {
                diagnostics.push(errors::own_subset_as_stage(value.at, &value.text, set_name));
                continue;
            }
            if matches!(schema.subsets[index].kind, SubsetKind::Stage { .. }) {
                shared.get_or_insert(value);
                continue;
            }
            if resolver.would_cycle(&stage, owner) {
                diagnostics.push(errors::stage_inheritance_cycle(
                    value.at,
                    &value.text,
                    set_name,
                ));
                continue;
            }
            schema.subsets[index].kind = kind;
        } else {
            resolver.bind_qualifier(set.clone(), value.text.clone(), schema.subsets.len());
            schema.subsets.push(Subset {
                qualifier: value.text.clone(),
                set: set_name.clone(),
                kind,
                fields: Vec::new(),
                uniques: Vec::new(),
            });
        }
        if within.is_some() {
            resolver.link_stage(stage, owner.clone());
        }
    }
    if let Some(value) = shared {
        diagnostics.push(errors::shared_stage_value(value.at, &value.text, set_name));
    }
}

pub(super) fn check_declarations(
    names: &Names<'_>,
    resolver: &Resolver,
    schema: &Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for block in &names.blocks {
        if let Some(BlockId::Subset(set, qualifier)) = &block.domain
            && let Some(index) = resolver.qualifier(set, qualifier).found()
            && matches!(schema.subsets[index].kind, SubsetKind::Stage { .. })
            && block.declaration.count != Count::Set
            && let Some(qualifier) = block.declaration.words.first()
        {
            diagnostics.push(errors::stage_declaration(
                qualifier.at,
                &qualifier.text,
                &schema.subsets[index].set,
            ));
        }
    }
}
