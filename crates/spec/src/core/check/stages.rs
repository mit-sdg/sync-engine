//! Binds stage qualifiers and establishes the field scopes that they inherit.

use crate::problem::ProblemKind::*;
use crate::schema::{Subset, SubsetKind};
use crate::written::{Count, Name};

use super::Check;
use super::names::Block;
use super::resolve::BlockId;

impl Check<'_> {
    pub(super) fn bind_stages(
        &mut self,
        owner: BlockId,
        values: &[&Name],
        classification: &str,
        field: &str,
    ) {
        let (set, within) = match owner {
            BlockId::Set(set) => (set, None),
            BlockId::Subset(set, index) => {
                (set, Some(self.schema.subsets[index].qualifier.clone()))
            }
            _ => return,
        };
        let set_name = &self.schema.sets[set].name;
        let mut shared = None;
        for &value in values {
            let kind = SubsetKind::Stage {
                classification: classification.into(),
                field: field.into(),
                within: within.clone(),
            };
            let index = if let Some(index) = self.resolver.qualifier(set, &value.text) {
                let stage = BlockId::Subset(set, index);
                if owner == stage {
                    self.problems.push(
                        OwnSubsetAsStage((value.text).to_owned(), set_name.to_owned()).at(value.at),
                    );
                    continue;
                }
                if matches!(self.schema.subsets[index].kind, SubsetKind::Stage { .. }) {
                    shared.get_or_insert(value);
                    continue;
                }
                if self.resolver.would_cycle(&stage, &owner) {
                    self.problems.push(
                        StageInheritanceCycle((value.text).to_owned(), set_name.to_owned())
                            .at(value.at),
                    );
                    continue;
                }
                self.schema.subsets[index].kind = kind;
                index
            } else {
                let index = self.schema.subsets.len();
                self.resolver.bind_qualifier(set, value.text.clone(), index);
                self.schema.subsets.push(Subset {
                    qualifier: value.text.clone(),
                    set: set_name.clone(),
                    kind,
                    fields: Vec::new(),
                    uniques: Vec::new(),
                });
                index
            };
            if within.is_some() {
                self.resolver.link_stage(BlockId::Subset(set, index), owner);
            }
        }
        if let Some(value) = shared {
            self.problems
                .push(SharedStageValue((value.text).to_owned(), set_name.to_owned()).at(value.at));
        }
    }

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
