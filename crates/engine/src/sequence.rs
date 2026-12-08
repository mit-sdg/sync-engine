use std::collections::VecDeque;

use crate::{Flow, Ref, Relations, Store, flow::Slot};

/// A seq field with positional edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sequence<T>(Vec<T>);

impl<T> Default for Sequence<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Sequence<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn append(&mut self, element: T) {
        self.0.push(element);
    }

    pub fn remove(&mut self, position: usize) -> Option<T> {
        (position < self.0.len()).then(|| self.0.remove(position))
    }

    /// Moves an element using pre-move indices.
    pub fn move_before(&mut self, position: usize, before: usize) -> bool {
        if position >= self.0.len() || before >= self.0.len() {
            return false;
        }
        if position != before {
            let element = self.0.remove(position);
            self.0
                .insert(before - usize::from(position < before), element);
        }
        true
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Order(Slot<VecDeque<Ref>>, Relations);

impl Order {
    pub fn new(store: &mut Store, relations: Relations) -> Self {
        Self(store.slot(VecDeque::new()), relations)
    }

    pub(crate) fn index(self) -> usize {
        self.0.index
    }

    pub(crate) fn restore(self, flow: &mut Flow<'static>, members: Vec<Ref>) {
        if let Some(order) = flow.slot_mut(self.0) {
            *order = members.into();
        }
    }

    pub fn iter<'a>(self, flow: &'a Flow<'_>) -> impl Iterator<Item = Ref> + use<'a> {
        flow.slot(self.0).into_iter().flatten().copied()
    }

    pub fn append(self, flow: &mut Flow<'static>, id: Ref) {
        if let Some(order) = flow.slot(self.0) {
            self.put(flow, id, (None, Some(order.len())));
        }
    }

    pub fn remove(self, flow: &mut Flow<'static>, id: Ref) {
        if let Some(from) = self.position(flow, id) {
            self.put(flow, id, (Some(from), None));
        }
    }

    pub fn move_before(self, flow: &mut Flow<'static>, id: Ref, before: Ref) -> bool {
        let (Some(from), Some(to)) = (self.position(flow, id), self.position(flow, before)) else {
            return false;
        };
        if from != to {
            self.put(flow, id, (Some(from), Some(to - usize::from(from < to))));
        }
        true
    }

    fn position(self, flow: &Flow, id: Ref) -> Option<usize> {
        flow.slot(self.0)?.iter().position(|&entry| entry == id)
    }

    fn put(self, flow: &mut Flow<'static>, id: Ref, positions: (Option<usize>, Option<usize>)) {
        flow.replace(self.0, self.1, positions, move |order, (from, to)| {
            if let Some(from) = from {
                order.remove(from);
            }
            if let Some(to) = to {
                order.insert(to, id);
            }
            (to, from)
        });
    }
}
