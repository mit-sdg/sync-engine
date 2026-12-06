//! Binds stage qualifiers and establishes the field scopes that they inherit.

use crate::problem::{Problem, ProblemKind::*};
use crate::schema::{Subset, SubsetKind};
use crate::written::{Count, Name};

use super::Check;
use super::names::Block;
use super::resolve::BlockId;

pub(super) fn bind(
    owner: BlockId,
    values: &[&Name],
    classification: &str,
    field: &str,
    check: &mut Check<'_>,
    diagnostics: &mut Vec<Problem>,
) {
    let (set, within) = match owner {
        BlockId::Set(set) => (set, None),
        BlockId::Subset(set, index) => (set, Some(check.schema.subsets[index].qualifier.clone())),
        _ => return,
    };
    let set_name = &check.schema.sets[set].name;
    let mut shared = None;
    for &value in values {
        let kind = SubsetKind::Stage {
            classification: classification.into(),
            field: field.into(),
            within: within.clone(),
        };
        let index = if let Some(index) = check.resolver.qualifier(set, &value.text) {
            let stage = BlockId::Subset(set, index);
            if owner == stage {
                diagnostics.push(
                    OwnSubsetAsStage((value.text).to_owned(), set_name.to_owned()).at(value.at),
                );
                continue;
            }
            if matches!(check.schema.subsets[index].kind, SubsetKind::Stage { .. }) {
                shared.get_or_insert(value);
                continue;
            }
            if check.resolver.would_cycle(&stage, &owner) {
                diagnostics.push(
                    StageInheritanceCycle((value.text).to_owned(), set_name.to_owned())
                        .at(value.at),
                );
                continue;
            }
            check.schema.subsets[index].kind = kind;
            index
        } else {
            let index = check.schema.subsets.len();
            check
                .resolver
                .bind_qualifier(set, value.text.clone(), index);
            check.schema.subsets.push(Subset {
                qualifier: value.text.clone(),
                set: set_name.clone(),
                kind,
                fields: Vec::new(),
                uniques: Vec::new(),
            });
            index
        };
        if within.is_some() {
            check
                .resolver
                .link_stage(BlockId::Subset(set, index), owner);
        }
    }
    if let Some(value) = shared {
        diagnostics
            .push(SharedStageValue((value.text).to_owned(), set_name.to_owned()).at(value.at));
    }
}

impl Check<'_> {
    pub(super) fn check_stage_declarations(&mut self, blocks: &[Block<'_>]) {
        for block in blocks {
            if let Some(declaration) = block.declaration
                && let BlockId::Subset(_, index) = block.id
                && matches!(self.schema.subsets[index].kind, SubsetKind::Stage { .. })
                && declaration.count != Count::Set
                && let Some(qualifier) = declaration.words.first()
            {
                self.problems.push(
                    StageDeclaration(
                        (qualifier.text).to_owned(),
                        (self.schema.subsets[index].set).to_owned(),
                    )
                    .at(qualifier.at),
                );
            }
        }
    }
}
