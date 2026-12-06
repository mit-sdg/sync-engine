//! Bindings of concept-wide names, set qualifiers, and block fields.

use std::collections::{HashMap, HashSet};

use crate::{Position, schema::Type, written::Member};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum BlockId {
    Set(usize),
    Subset(usize, usize),
    Singleton(usize),
    Local(usize),
}

#[derive(Clone, Copy)]
pub(super) struct FieldBinding {
    pub collection: bool,
    pub optional: bool,
}

struct FieldSlot {
    at: Position,
    checked: Option<FieldBinding>,
}

#[derive(Default)]
pub(super) struct Resolver {
    pub parameters: HashSet<String>,
    pub sets: HashMap<String, usize>,
    pub members: HashMap<String, usize>,
    pub singletons: HashMap<String, usize>,
    pub classifications: HashSet<String>,
    qualifiers: HashMap<usize, HashMap<String, usize>>,
    fields: HashMap<BlockId, HashMap<String, FieldSlot>>,
    within: HashMap<BlockId, BlockId>,
}

impl Resolver {
    pub fn qualifier(&self, set: usize, name: &str) -> Option<usize> {
        self.qualifiers.get(&set)?.get(name).copied()
    }

    pub fn bind_qualifier(&mut self, set: usize, name: String, index: usize) {
        self.qualifiers.entry(set).or_default().insert(name, index);
    }

    pub fn element_block(&self, element: &Type) -> Option<BlockId> {
        match element {
            Type::Member { set } => Some(BlockId::Set(*self.sets.get(set)?)),
            Type::SubsetMember { set, qualifier } => {
                let set = *self.sets.get(set)?;
                Some(BlockId::Subset(set, self.qualifier(set, qualifier)?))
            }
            _ => None,
        }
    }

    pub(super) fn index_fields(&mut self, block: &BlockId, members: &[Member]) {
        for member in members {
            let (at, nested) = match member {
                Member::Field(field) => {
                    self.fields
                        .entry(*block)
                        .or_default()
                        .entry(super::fields::field_name(field))
                        .or_insert(FieldSlot {
                            at: field.at,
                            checked: None,
                        });
                    (field.at, field.members.as_slice())
                }
                Member::Unrecognized(line) => (line.text.at, line.members.as_slice()),
                _ => continue,
            };
            if !nested.is_empty() {
                self.index_fields(&BlockId::Local(at.line), nested);
            }
        }
    }

    pub(super) fn duplicate_field(&self, block: &BlockId, at: Position, name: &str) -> bool {
        self.written_field(block, name) != Some(at)
            || self
                .ancestors(block)
                .any(|owner| self.written_field(&owner, name).is_some())
    }

    fn written_field(&self, block: &BlockId, name: &str) -> Option<Position> {
        Some(self.fields.get(block)?.get(name)?.at)
    }

    pub(super) fn bind_field(&mut self, block: &BlockId, name: &str, field: FieldBinding) {
        if let Some(slot) = self
            .fields
            .get_mut(block)
            .and_then(|fields| fields.get_mut(name))
        {
            slot.checked = Some(field);
        }
    }

    pub(super) fn field(&self, block: &BlockId, name: &str) -> Option<(BlockId, FieldBinding)> {
        std::iter::once(*block)
            .chain(self.ancestors(block))
            .find_map(|owner| {
                let field = self.fields.get(&owner)?.get(name)?.checked?;
                Some((owner, field))
            })
    }

    pub fn ancestors(&self, block: &BlockId) -> impl Iterator<Item = BlockId> + '_ {
        let set = match block {
            BlockId::Subset(set, _) => Some(BlockId::Set(*set)),
            _ => None,
        };
        self.enclosing_subsets(block).cloned().chain(set)
    }

    pub fn would_cycle(&self, stage: &BlockId, owner: &BlockId) -> bool {
        stage == owner || self.enclosing_subsets(owner).any(|parent| parent == stage)
    }

    pub fn link_stage(&mut self, stage: BlockId, owner: BlockId) {
        self.within.insert(stage, owner);
    }

    fn enclosing_subsets<'a>(
        &'a self,
        block: &BlockId,
    ) -> impl Iterator<Item = &'a BlockId> + use<'a> {
        std::iter::successors(self.within.get(block), |parent| self.within.get(*parent))
    }
}
