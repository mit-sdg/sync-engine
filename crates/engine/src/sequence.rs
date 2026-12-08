use std::collections::VecDeque;

use crate::{
    Fault, FaultKind, Flow, Key, Ref, Relations, Store, flow::Slot, persistence::OrderEdit,
    savepoint::Write, wire::BadInput,
};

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
pub(crate) struct Order(Slot<VecDeque<Ref>>, Relations, Key);

impl Order {
    pub fn new(store: &mut Store, relations: Relations, key: Key) -> Self {
        Self(store.slot(VecDeque::new()), relations, key)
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

    pub(crate) fn initial(
        self,
        flow: &Flow,
        edits: &[OrderEdit<Ref>],
    ) -> Result<VecDeque<Ref>, BadInput> {
        let order = flow.slot(self.0).ok_or(BadInput::Expected("a sequence"))?;
        let inserts = edits.iter().filter(|edit| edit.from.is_none()).count();
        let removals = edits.iter().filter(|edit| edit.to.is_none()).count();
        if order.len().checked_add(removals) == Some(inserts) {
            return Ok(VecDeque::new());
        }
        let mut initial = order.clone();
        for edit in edits.iter().rev() {
            edit.reversed().apply(&mut initial)?;
        }
        Ok(initial)
    }

    fn put(self, flow: &mut Flow<'static>, id: Ref, (from, to): (Option<usize>, Option<usize>)) {
        let Some(order) = flow.slot_mut(self.0) else {
            return;
        };
        let edit = OrderEdit { id, from, to };
        if edit.apply(order).is_err() {
            flow.fault(Fault::at(FaultKind::Journal, self.2.declaration()));
            return;
        }
        flow.journal.push(
            Box::new(move |slots| {
                if let Some(order) = slots.get_mut(self.0) {
                    let _ = edit.reversed().apply(order);
                }
            }),
            self.1.index(),
            self.index(),
            Write::Order(edit),
        );
    }
}
