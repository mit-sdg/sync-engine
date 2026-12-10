mod tags;

pub(crate) use tags::TaggedOrder;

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
pub(crate) struct Order(Slot<TaggedOrder<Ref>>, Relations, Key);

impl Order {
    pub fn new(store: &mut Store, relations: Relations, key: Key) -> Self {
        Self(store.slot(TaggedOrder::new()), relations, key)
    }

    pub(crate) fn index(self) -> usize {
        self.0.index
    }

    pub(crate) fn restore(
        self,
        flow: &mut Flow<'static>,
        members: Vec<Ref>,
    ) -> Result<(), BadInput> {
        if let Some(order) = flow.slot_mut(self.0) {
            *order = TaggedOrder::from_members(members).map_err(|_| {
                BadInput::Expected("sequence order containing every member exactly once")
            })?;
        }
        Ok(())
    }

    pub fn iter<'a>(self, flow: &'a Flow<'_>) -> impl Iterator<Item = Ref> + use<'a> {
        flow.slot(self.0)
            .into_iter()
            .flat_map(TaggedOrder::iter)
            .copied()
    }

    pub fn sorted<I: Iterator<Item = Ref>>(
        self,
        flow: &Flow,
        matches: I,
    ) -> impl Iterator<Item = Ref> + use<I> {
        let mut matches: Vec<_> = match flow.slot(self.0) {
            Some(order) => matches
                .filter_map(|id| Some((order.tag(&id)?, id)))
                .collect(),
            None => Vec::new(),
        };
        matches.sort_unstable_by_key(|&(tag, _)| tag);
        matches.into_iter().map(|(_, id)| id)
    }

    pub fn append(self, flow: &mut Flow<'static>, id: Ref) {
        self.put(flow, OrderEdit::Append { id });
    }

    pub fn remove(self, flow: &mut Flow<'static>, id: Ref) {
        if flow.slot(self.0).and_then(|order| order.tag(&id)).is_some() {
            self.put(flow, OrderEdit::Remove { id });
        }
    }

    pub fn move_before(self, flow: &mut Flow<'static>, id: Ref, before: Ref) -> bool {
        let Some(order) = flow.slot(self.0) else {
            return false;
        };
        if order.tag(&id).is_none() || order.tag(&before).is_none() {
            return false;
        }
        if id != before {
            self.put(
                flow,
                OrderEdit::Move {
                    id,
                    before: Some(before),
                },
            );
        }
        true
    }

    fn put(self, flow: &mut Flow<'static>, edit: OrderEdit<Ref>) {
        let Some(order) = flow.slot_mut(self.0) else {
            return;
        };
        let id = *edit.id();
        let next = order.successor(&id).copied();
        if order.apply(&edit).is_err() {
            flow.fault(Fault::at(FaultKind::Journal, self.2.declaration()));
            return;
        }
        flow.journal.push(
            Box::new(move |slots| {
                if let Some(order) = slots.get_mut(self.0) {
                    match edit {
                        OrderEdit::Append { .. } => order.remove(&id),
                        OrderEdit::Move { .. } | OrderEdit::Remove { .. } => {
                            let _ = order.place(id, next.as_ref());
                        }
                    }
                }
            }),
            self.1.index(),
            self.index(),
            Write::Order(edit),
        );
    }
}
