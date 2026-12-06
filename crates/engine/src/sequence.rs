use std::collections::BTreeMap;

use crate::{Fault, FaultKind, Flow, Ref, Store, flow::Slot};

// A retag must leave room even for the largest addressable number of entries.
const GAP: i128 = 1 << 48;

/// A field seq may repeat elements; writes address positions, not values.
#[derive(Clone, Debug)]
pub struct Sequence<T>(BTreeMap<i128, T>);

impl<T> Default for Sequence<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T> Sequence<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.values()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn append(&mut self, element: T) {
        if let Some(tag) = tail(&self.0) {
            self.0.insert(tag, element);
        } else {
            self.0 = retag(std::mem::take(&mut self.0)).collect();
            self.append(element);
        }
    }

    pub fn remove(&mut self, position: usize) -> Option<T> {
        let tag = *self.0.keys().nth(position)?;
        self.0.remove(&tag)
    }

    /// Positions are zero-based and refer to the order before the move.
    pub fn move_before(&mut self, position: usize, before: usize) -> bool {
        let Some(&before_tag) = self.0.keys().nth(before) else {
            return false;
        };
        let Some(&tag) = self.0.keys().nth(position) else {
            return false;
        };
        if tag == before_tag {
            return true;
        }
        let next = match gap_before(&self.0, before_tag, tag) {
            Some(next) => next,
            None => {
                self.0 = retag(std::mem::take(&mut self.0)).collect();
                return self.move_before(position, before);
            }
        };
        if let Some(element) = self.0.remove(&tag) {
            self.0.insert(next, element);
        }
        true
    }
}

fn tail<T>(entries: &BTreeMap<i128, T>) -> Option<i128> {
    entries
        .last_key_value()
        .map_or(Some(0), |(&tag, _)| tag.checked_add(GAP))
}

fn gap_before<T>(entries: &BTreeMap<i128, T>, before: i128, moving: i128) -> Option<i128> {
    let previous = entries
        .range(..before)
        .rev()
        .find(|(tag, _)| **tag != moving);
    if let Some((&previous, _)) = previous {
        let midpoint = previous.midpoint(before);
        (midpoint != previous && midpoint != before).then_some(midpoint)
    } else {
        before.checked_sub(GAP)
    }
}

fn retag<T>(entries: BTreeMap<i128, T>) -> impl Iterator<Item = (i128, T)> {
    entries
        .into_values()
        .enumerate()
        .map(|(i, value)| (i as i128 * GAP, value))
}

#[derive(Default)]
struct Tags {
    ordered: BTreeMap<i128, Ref>,
    by_id: BTreeMap<Ref, i128>,
}

impl Tags {
    fn put(&mut self, id: Ref, next: Option<i128>) -> Option<i128> {
        let old = self.by_id.remove(&id);
        if let Some(tag) = old {
            self.ordered.remove(&tag);
        }
        if let Some(tag) = next {
            self.ordered.insert(tag, id);
            self.by_id.insert(id, tag);
        }
        old
    }
}

/// Top-level seqs contain each identity at most once, with direct tag lookup.
#[derive(Clone, Copy)]
pub struct Order(Slot<Tags>);

impl Order {
    pub fn new(store: &mut Store) -> Self {
        Self(store.slot(Tags::default()))
    }

    pub fn iter<'a>(self, flow: &'a Flow<'_>) -> impl Iterator<Item = Ref> + use<'a> {
        flow.slot(self.0)
            .into_iter()
            .flat_map(|tags| tags.ordered.values().copied())
    }

    pub fn append(self, flow: &mut Flow<'_>, id: Ref) {
        let Some(tags) = flow.slot(self.0) else {
            flow.fault(Fault::new(FaultKind::WrongStore, "seq", vec![]));
            return;
        };
        if tags.by_id.contains_key(&id) {
            return;
        }
        if let Some(tag) = tail(&tags.ordered) {
            self.put(flow, id, Some(tag));
        } else if self.retag(flow) {
            self.append(flow, id);
        }
    }

    pub fn remove(self, flow: &mut Flow<'_>, id: Ref) {
        self.put(flow, id, None);
    }

    pub fn move_before(self, flow: &mut Flow<'_>, id: Ref, before: Ref) -> bool {
        let Some(tags) = flow.slot(self.0) else {
            return false;
        };
        let (Some(&moving), Some(&before_tag)) = (tags.by_id.get(&id), tags.by_id.get(&before))
        else {
            return false;
        };
        if moving == before_tag {
            return true;
        }
        if let Some(next) = gap_before(&tags.ordered, before_tag, moving) {
            self.put(flow, id, Some(next));
            return true;
        }
        self.retag(flow) && self.move_before(flow, id, before)
    }

    // A retag only moves tags, never the rows they order.
    fn retag(self, flow: &mut Flow<'_>) -> bool {
        let Some(tags) = flow.slot_mut(self.0) else {
            return false;
        };
        let old = std::mem::take(tags);
        for (&id, next) in old.ordered.values().zip(0i128..) {
            tags.put(id, Some(next * GAP));
        }
        flow.undo(move |store| {
            if let Some(tags) = store.get_mut(self.0) {
                *tags = old;
            }
        });
        true
    }

    fn put(self, flow: &mut Flow<'_>, id: Ref, next: Option<i128>) {
        let Some(tags) = flow.slot_mut(self.0) else {
            flow.fault(Fault::new(FaultKind::WrongStore, "seq", vec![]));
            return;
        };
        let old = tags.put(id, next);
        flow.undo(move |store| {
            if let Some(tags) = store.get_mut(self.0) {
                tags.put(id, old);
            }
        });
    }
}
