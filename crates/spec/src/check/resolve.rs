//! Name bindings, including the declarations that could not be kept.

use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::errors::{Diagnostic, Position};
use crate::schema::Schema;

#[derive(Clone, Copy)]
pub(super) enum Lookup<T> {
    Found(T),
    Failed(Position),
    Missing,
}

impl<T> Lookup<T> {
    pub fn found(self) -> Option<T> {
        match self {
            Self::Found(value) => Some(value),
            Self::Failed(_) | Self::Missing => None,
        }
    }

    pub fn map<U>(self, map: impl FnOnce(T) -> U) -> Lookup<U> {
        match self {
            Self::Found(value) => Lookup::Found(map(value)),
            Self::Failed(origin) => Lookup::Failed(origin),
            Self::Missing => Lookup::Missing,
        }
    }

    pub fn or(self, other: impl FnOnce() -> Self) -> Self {
        match self {
            Self::Found(_) => self,
            Self::Missing => other(),
            Self::Failed(_) => match other() {
                found @ Self::Found(_) => found,
                Self::Failed(_) | Self::Missing => self,
            },
        }
    }

    pub fn require(
        self,
        diagnostics: &mut Vec<Diagnostic>,
        unknown: impl FnOnce() -> Diagnostic,
    ) -> Option<T> {
        if matches!(self, Self::Missing) {
            diagnostics.push(unknown());
        }
        self.found()
    }
}

#[derive(Clone)]
pub(super) struct Bindings<K, V>(HashMap<K, Lookup<V>>);

impl<K, V> Default for Bindings<K, V> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<K: Eq + Hash, V> Bindings<K, V> {
    pub fn get<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> Lookup<&V>
    where
        K: Borrow<Q>,
    {
        match self.0.get(key) {
            Some(Lookup::Found(value)) => Lookup::Found(value),
            Some(Lookup::Failed(origin)) => Lookup::Failed(*origin),
            Some(Lookup::Missing) | None => Lookup::Missing,
        }
    }

    pub fn bind(&mut self, key: K, value: V) {
        self.0.insert(key, Lookup::Found(value));
    }

    pub fn fail(&mut self, key: K, origin: Position) {
        self.0
            .entry(key)
            .and_modify(|binding| {
                if let Lookup::Failed(first) = binding {
                    *first = (*first).min(origin);
                }
            })
            .or_insert(Lookup::Failed(origin));
    }
}

impl<T: Copy> Lookup<&T> {
    pub fn copied(self) -> Lookup<T> {
        self.map(|value| *value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum SetName {
    Written(String),
    // Without a binding, no set spelling can be inferred from a member type.
    UnboundMember(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum BlockId {
    Set(SetName),
    Subset(SetName, String),
    Singleton(usize),
    // Nested and rejected blocks have no checked owner; their opener is unique.
    Local(usize),
}

#[derive(Clone, Copy)]
pub(super) struct FieldBinding {
    pub collection: bool,
    pub optional: bool,
}

#[derive(Clone, Copy)]
pub(super) enum ClassificationBinding {
    Written,
    Checked(usize),
}

#[derive(Default)]
pub(super) struct Resolver {
    pub parameters: Bindings<String, ()>,
    pub sets: Bindings<String, usize>,
    pub members: Bindings<String, usize>,
    pub singletons: Bindings<String, usize>,
    pub classifications: Bindings<String, ClassificationBinding>,
    qualifiers: HashMap<SetName, Bindings<String, usize>>,
    written_fields: HashMap<BlockId, Bindings<String, Position>>,
    fields: HashMap<BlockId, Bindings<String, FieldBinding>>,
    within: HashMap<BlockId, Vec<BlockId>>,
    ancestors: HashMap<BlockId, Vec<BlockId>>,
}

impl Resolver {
    pub fn member_set(&self, member: &str, schema: &Schema) -> (Lookup<usize>, SetName) {
        let binding = self.members.get(member).copied();
        let set = match binding {
            Lookup::Found(index) => SetName::Written(schema.sets[index].name.clone()),
            Lookup::Failed(_) | Lookup::Missing => SetName::UnboundMember(member.into()),
        };
        (binding, set)
    }

    pub fn subset_member(&self, qualifier: &str, member: &str, schema: &Schema) -> Lookup<usize> {
        let (binding, set) = self.member_set(member, schema);
        match binding {
            Lookup::Found(_) | Lookup::Missing => self.qualifier(&set, qualifier),
            Lookup::Failed(origin) => Lookup::Failed(origin),
        }
    }

    pub fn collection_set(&self, name: &str, qualifier: Option<&str>) -> Lookup<usize> {
        let binding = self.sets.get(name).copied();
        // A rejected subset may still account for a collection using its exact plural.
        if matches!(binding, Lookup::Missing)
            && let Some(qualifier) = qualifier
            && let Lookup::Failed(origin) =
                self.qualifier(&SetName::Written(name.into()), qualifier)
        {
            return Lookup::Failed(origin);
        }
        binding
    }

    pub fn qualifier(&self, set: &SetName, name: &str) -> Lookup<usize> {
        self.qualifiers
            .get(set)
            .map_or(Lookup::Missing, |names| names.get(name).copied())
    }

    pub fn bind_qualifier(&mut self, set: SetName, name: String, index: usize) {
        self.qualifiers.entry(set).or_default().bind(name, index);
    }

    pub fn fail_qualifier(&mut self, set: SetName, name: String, origin: Position) {
        self.qualifiers.entry(set).or_default().fail(name, origin);
    }

    pub fn write_field(&mut self, block: &BlockId, name: String, at: Position) {
        let fields = self.written_fields.entry(block.clone()).or_default();
        if fields.get(&name).found().is_none() {
            fields.bind(name, at);
        }
    }

    pub fn written_field(&self, block: &BlockId, name: &str) -> Lookup<Position> {
        self.written_fields
            .get(block)
            .map_or(Lookup::Missing, |fields| fields.get(name).copied())
    }

    pub fn bind_field(&mut self, block: &BlockId, name: String, field: FieldBinding) {
        self.fields
            .entry(block.clone())
            .or_default()
            .bind(name, field);
    }

    pub fn fail_field(&mut self, block: &BlockId, name: String, origin: Position) {
        self.fields
            .entry(block.clone())
            .or_default()
            .fail(name, origin);
    }

    pub fn field<'a>(
        &'a self,
        block: &'a BlockId,
        name: &str,
    ) -> Lookup<(&'a BlockId, FieldBinding)> {
        let mut result = Lookup::Missing;
        for owner in std::iter::once(block).chain(self.ancestors(block)) {
            match self.fields.get(owner).map(|fields| fields.get(name)) {
                Some(Lookup::Found(field)) => return Lookup::Found((owner, *field)),
                Some(Lookup::Failed(origin)) if matches!(result, Lookup::Missing) => {
                    result = Lookup::Failed(origin);
                }
                _ => {}
            }
        }
        result
    }

    pub fn inherited_field(&self, block: &BlockId, name: &str) -> Lookup<Position> {
        self.ancestors(block)
            .iter()
            .fold(Lookup::Missing, |binding, ancestor| {
                binding.or(|| self.written_field(ancestor, name))
            })
    }

    pub fn inherit_scope(&mut self, block: BlockId, domain: &BlockId) {
        self.ancestors
            .insert(block, self.ancestors(domain).to_vec());
    }

    pub fn ancestors(&self, block: &BlockId) -> &[BlockId] {
        self.ancestors.get(block).map_or(&[], Vec::as_slice)
    }

    pub fn would_cycle(&self, stage: &BlockId, owner: &BlockId) -> bool {
        stage == owner || self.enclosing_subsets(owner).contains(stage)
    }

    pub fn link_stage(&mut self, stage: BlockId, owner: BlockId) {
        self.within.entry(stage).or_default().push(owner);
    }

    pub fn finish_stages(&mut self, blocks: impl IntoIterator<Item = BlockId>) {
        for block in blocks {
            if self.ancestors.contains_key(&block) {
                continue;
            }
            let mut ancestors = self.enclosing_subsets(&block);
            if let BlockId::Subset(set, _) = &block {
                ancestors.push(BlockId::Set(set.clone()));
            }
            self.ancestors.insert(block, ancestors);
        }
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
