use std::{collections::BTreeMap, mem};

use crate::Ref;

pub(super) enum Entry<T> {
    Reserved,
    Filled(T),
}

type Origin = (u32, u32);
type Slots<T> = Vec<Option<Entry<T>>>;

pub(super) struct Rows<T> {
    owned: Option<Origin>,
    local: Slots<T>,
    outside: BTreeMap<Origin, Slots<T>>,
    sparse: BTreeMap<Ref, Entry<T>>,
}

impl<T> Rows<T> {
    pub(super) fn new(owned: Option<Ref>) -> Self {
        Self {
            owned: owned.map(origin),
            local: Vec::new(),
            outside: BTreeMap::new(),
            sparse: BTreeMap::new(),
        }
    }

    pub(super) fn get(&self, id: Ref) -> Option<&Entry<T>> {
        let origin = origin(id);
        let slots = if self.owned == Some(origin) {
            Some(&self.local)
        } else {
            self.outside.get(&origin)
        };
        slots
            .and_then(|slots| slots.get(index(id)?))
            .and_then(Option::as_ref)
            .or_else(|| self.sparse.get(&id))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.sparse.is_empty()
            && self.local.iter().all(Option::is_none)
            && self.outside.values().flatten().all(Option::is_none)
    }

    pub(super) fn ids(&self) -> Vec<Ref> {
        let dense = self
            .owned
            .iter()
            .map(|origin| (origin, &self.local))
            .chain(&self.outside);
        let mut ids: Vec<_> = dense
            .flat_map(|(&(namespace, origin), slots)| {
                slots.iter().enumerate().filter_map(move |(index, entry)| {
                    entry.as_ref()?;
                    let number = u64::try_from(index).ok()?.checked_add(1)?;
                    Some(Ref {
                        namespace,
                        origin,
                        number,
                    })
                })
            })
            .chain(self.sparse.keys().copied())
            .collect();
        ids.sort_unstable();
        ids
    }

    pub(super) fn replace(&mut self, id: Ref, entry: Option<Entry<T>>) -> Option<Entry<T>> {
        if let Some(old) = self.sparse.remove(&id) {
            if let Some(entry) = entry {
                self.sparse.insert(id, entry);
            }
            return Some(old);
        }
        let origin = origin(id);
        let slots = if self.owned == Some(origin) {
            &mut self.local
        } else if entry.is_some() {
            self.outside.entry(origin).or_default()
        } else {
            self.outside.get_mut(&origin)?
        };
        if let Some(index) = index(id) {
            if let Some(slot) = slots.get_mut(index) {
                return mem::replace(slot, entry);
            }
            // A far-away identity must not force allocation for every intervening slot.
            if entry.is_some()
                && index - slots.len() < 1024
                && slots.try_reserve(index - slots.len() + 1).is_ok()
            {
                slots.resize_with(index, || None);
                slots.push(entry);
                return None;
            }
        }
        self.sparse.insert(id, entry?)
    }
}

fn origin(id: Ref) -> Origin {
    (id.namespace, id.origin)
}

fn index(id: Ref) -> Option<usize> {
    usize::try_from(id.number.checked_sub(1)?).ok()
}
