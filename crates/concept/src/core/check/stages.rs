//! Stage qualifiers and their inherited field scopes.

use crate::problem::ProblemKind::*;
use crate::schema::{Subset, SubsetKind};
use crate::written::{Count, Name};

use super::Check;
use super::names::Block;
use super::resolve::BlockId;

impl Check<'_> {
    pub(super) fn bind_stages(
        &mut self,
        set: usize,
        values: &[&Name],
        classification: &str,
        field: &str,
    ) {
        let set_name = &self.schema.sets[set].name;
        for &value in values {
            let kind = SubsetKind::Stage {
                classification: classification.into(),
                field: field.into(),
            };
            if let Some(index) = self.resolver.qualifier(set, &value.text) {
                if matches!(self.schema.subsets[index].kind, SubsetKind::Stage { .. }) {
                    self.problems
                        .push(SharedStageValue(value.text.clone(), set_name.clone()).at(value.at));
                    continue;
                }
                self.schema.subsets[index].kind = kind;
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
            }
        }
    }

    pub(super) fn check_stage_declarations(&mut self, blocks: &[Block<'_>]) {
        for block in blocks {
            let declaration = block.declaration;
            if let BlockId::Subset(_, index) = block.id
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
