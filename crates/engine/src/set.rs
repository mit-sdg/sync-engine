use std::{
    collections::{BTreeMap, HashMap},
    hash::Hash,
};

use crate::{Key, RowRef};

/// A set field's elements and pair fields.
#[derive(Clone, Debug)]
pub struct Pairs<K, V> {
    keys: HashMap<K, usize>,
    entries: BTreeMap<usize, (K, V)>,
}

impl<K, V> Default for Pairs<K, V> {
    fn default() -> Self {
        Self {
            keys: HashMap::new(),
            entries: BTreeMap::new(),
        }
    }
}

impl<K: Clone + Eq + Hash, V> Pairs<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: K, value: V) -> Option<V> {
        if let Some(position) = self.keys.get(&key)
            && let Some((_, old)) = self.entries.get_mut(position)
        {
            return Some(std::mem::replace(old, value));
        }
        let position = match self.entries.last_key_value() {
            Some((&usize::MAX, _)) => {
                // Pair positions are local to this row image.
                self.entries = std::mem::take(&mut self.entries)
                    .into_values()
                    .enumerate()
                    .collect();
                for (&position, (key, _)) in &self.entries {
                    self.keys.insert(key.clone(), position);
                }
                self.entries.len()
            }
            Some((&last, _)) => last + 1,
            None => 0,
        };
        self.keys.insert(key.clone(), position);
        self.entries.insert(position, (key, value));
        None
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.entries
            .remove(&self.keys.remove(key)?)
            .map(|(_, value)| value)
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries
            .get(self.keys.get(key)?)
            .map(|(_, value)| value)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.entries
            .get_mut(self.keys.get(key)?)
            .map(|(_, value)| value)
    }

    pub fn locate(&self, key: &K, owner: RowRef, field: Key) -> Option<(&V, RowRef)>
    where
        K: std::fmt::Debug,
    {
        let &position = self.keys.get(key)?;
        let (element, row) = self.entries.get(&position)?;
        Some((row, owner.pair(field, position, element)))
    }

    pub fn element(&self, position: usize) -> Option<&K> {
        self.entries.get(&position).map(|(key, _)| key)
    }

    pub fn indexed(&self) -> impl Iterator<Item = (usize, &K, &V)> {
        self.entries
            .iter()
            .map(|(&position, (key, value))| (position, key, value))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.values().map(|(key, value)| (key, value))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct Set<T>(Pairs<T, ()>);

impl<T> Default for Set<T> {
    fn default() -> Self {
        Self(Pairs::default())
    }
}

impl<T: Clone + Eq + Hash> Set<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, member: T) -> bool {
        self.0.set(member, ()).is_none()
    }
    pub fn remove(&mut self, member: &T) -> bool {
        self.0.remove(member).is_some()
    }
    pub fn contains(&self, member: &T) -> bool {
        self.0.get(member).is_some()
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter().map(|(member, ())| member)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
