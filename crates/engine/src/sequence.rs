mod tags;

pub(crate) use tags::TaggedOrder;

use crate::{
    Fault, FaultKind, Flow, Key, Ref, Relations, Store, flow::Slot, identity::IdentitySlots,
    persistence::OrderEdit, savepoint::Write, wire::BadInput,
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

type IdentityOrder = TaggedOrder<Ref, IdentitySlots<u64>>;

#[derive(Clone, Copy)]
pub(crate) struct Order(Slot<IdentityOrder>, Relations, Key);

pub(crate) enum MatchOrder {
    Identity,
    Unspecified,
}

impl Order {
    pub fn new(store: &mut Store, relations: Relations, key: Key, owned: Option<Ref>) -> Self {
        let order = TaggedOrder::with_index(IdentitySlots::new(owned));
        Self(store.slot(order), relations, key)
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
            order.restore(members).map_err(|_| {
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

    pub fn sorted<'a, I: Iterator<Item = Ref>>(
        self,
        flow: &'a Flow<'_>,
        matches: I,
        input_order: MatchOrder,
    ) -> impl Iterator<Item = Ref> + use<'a, I> {
        let (ordered, sorted) = match flow.slot(self.0) {
            Some(order)
                if matches!(input_order, MatchOrder::Identity) && order.identity_ordered =>
            {
                (Some((order, matches)), Vec::new())
            }
            Some(order) => {
                let mut tagged: Vec<_> = matches
                    .filter_map(|id| Some((order.tag(&id)?, id)))
                    .collect();
                if !tagged.is_sorted_by_key(|&(tag, _)| tag) {
                    tagged.sort_unstable_by_key(|&(tag, _)| tag);
                }
                (None, tagged)
            }
            None => (None, Vec::new()),
        };
        ordered
            .into_iter()
            .flat_map(|(order, matches)| matches.filter(move |id| order.tag(id).is_some()))
            .chain(sorted.into_iter().map(|(_, id)| id))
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
        let identity_ordered = order.identity_ordered;
        let next = match edit {
            OrderEdit::Append { .. } => None,
            _ => order.successor(&id).copied(),
        };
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
                    order.identity_ordered = identity_ordered;
                }
            }),
            self.1.index(),
            self.index(),
            Write::Order(edit),
        );
    }
}
