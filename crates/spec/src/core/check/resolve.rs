//! Bindings of concept-wide names, set qualifiers, and block fields.

use std::collections::{HashMap, HashSet};

use crate::{
    Position,
    problem::{BlockId, SetName},
    schema::Schema,
    written::Member,
};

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
pub(crate) struct Resolver {
    pub parameters: HashSet<String>,
    pub sets: HashMap<String, usize>,
    pub members: HashMap<String, usize>,
    pub singletons: HashMap<String, usize>,
    pub classifications: HashSet<String>,
    qualifiers: HashMap<SetName, HashMap<String, usize>>,
    fields: HashMap<BlockId, HashMap<String, FieldSlot>>,
    within: HashMap<BlockId, Vec<BlockId>>,
    local_domains: HashMap<BlockId, BlockId>,
}

impl Resolver {
    pub fn member_set(&self, member: &str, schema: &Schema) -> (Option<usize>, SetName) {
        let index = self.members.get(member).copied();
        let set = index.map_or_else(
            || SetName::UnboundMember(member.into()),
            |index| SetName::Written(schema.sets[index].name.clone()),
        );
        (index, set)
    }

    pub fn qualifier(&self, set: &SetName, name: &str) -> Option<usize> {
        self.qualifiers.get(set)?.get(name).copied()
    }

    pub fn bind_qualifier(&mut self, set: SetName, name: String, index: usize) {
        self.qualifiers.entry(set).or_default().insert(name, index);
    }

    pub(super) fn index_fields(&mut self, block: &BlockId, members: &[Member]) {
        for member in members {
            let (at, nested) = match member {
                Member::Field(field) => {
                    self.fields
                        .entry(block.clone())
                        .or_default()
                        .entry(super::fields::field_name(field))
                        .or_insert(FieldSlot {
                            at: field.at,
                            checked: None,
                        });
                    (field.at, field.members.as_slice())
                }
                Member::Unrecognized(line) => (line.text.at, line.block()),
                _ => continue,
            };
            if !nested.is_empty() {
                self.index_fields(&BlockId::Local(at.line), nested);
            }
        }
    }

    pub(super) fn duplicate_field(&self, block: &BlockId, at: Position, name: &str) -> bool {
        self.written_field(block, name) != Some(at)
            || (!matches!(block, BlockId::Local(_))
                && self
                    .ancestors(block)
                    .iter()
                    .any(|owner| self.written_field(owner, name).is_some()))
    }

    pub fn unbound_parent(&self, block: &BlockId) -> bool {
        matches!(
            self.local_domains.get(block),
            Some(BlockId::Subset(SetName::UnboundMember(_), _))
        )
    }

    pub fn written_field(&self, block: &BlockId, name: &str) -> Option<Position> {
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
        std::iter::once(block.clone())
            .chain(self.ancestors(block))
            .find_map(|owner| Some((owner.clone(), self.fields.get(&owner)?.get(name)?.checked?)))
    }

    pub fn inherit_scope(&mut self, block: BlockId, domain: BlockId) {
        self.local_domains.insert(block, domain);
    }

    pub fn ancestors(&self, block: &BlockId) -> Vec<BlockId> {
        let block = self.local_domains.get(block).unwrap_or(block);
        let mut ancestors = self.enclosing_subsets(block);
        if let BlockId::Subset(set, _) = block {
            ancestors.push(BlockId::Set(set.clone()));
        }
        ancestors
    }

    pub fn would_cycle(&self, stage: &BlockId, owner: &BlockId) -> bool {
        stage == owner || self.enclosing_subsets(owner).contains(stage)
    }

    pub fn link_stage(&mut self, stage: BlockId, owner: BlockId) {
        self.within.entry(stage).or_default().push(owner);
    }

    fn enclosing_subsets(&self, block: &BlockId) -> Vec<BlockId> {
        let mut ancestors = Vec::new();
        let mut seen = HashSet::new();
        let mut pending: Vec<_> = self.within.get(block).into_iter().flatten().rev().collect();
        while let Some(parent) = pending.pop() {
            if seen.insert(parent) {
                ancestors.push(parent.clone());
                pending.extend(self.within.get(parent).into_iter().flatten().rev());
            }
        }
        ancestors
    }
}
