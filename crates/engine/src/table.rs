use std::sync::Arc;

use crate::{
    Facts, Fault, FaultKind, Flow, Key, KeyPart, Members, Origin, Ref, Relations, RowRef, Store,
    flow::Slot,
    identity::IdentitySlots,
    savepoint::Write,
    sequence::{MatchOrder, Order},
};

/// Whether a block stores set membership or sequence order.
pub enum TableOrder {
    Set,
    Seq,
}

/// Who supplies a table's member identities.
pub enum TableSource {
    Owned,
    Parameter,
}

mod persisted;
#[cfg(test)]
mod tests;

enum Entry<T> {
    Reserved,
    Filled(T),
}

type Rows<T> = IdentitySlots<Entry<T>>;

/// A set or sequence of rows keyed by member identity.
pub struct Table<T> {
    rows: Slot<Rows<T>>,
    kind: Kind,
    order: Option<Order>,
    members: Members,
    pub(crate) key: Key,
    #[cfg(debug_assertions)]
    observe: Option<crate::siblings::Observe<T>>,
}

#[derive(Clone, Copy)]
enum Kind {
    Owned(Origin),
    Parameter,
    Subset,
}

impl<T> Copy for Table<T> {}
impl<T> Clone for Table<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Send + Sync + 'static> Table<T> {
    pub fn new(
        store: &mut Store,
        relations: Relations,
        key: Key,
        order: TableOrder,
        source: TableSource,
        collect: impl Fn(&T, &Flow, Ref, &mut Facts) + Send + Sync + 'static,
    ) -> Result<Self, Fault> {
        let kind = match source {
            TableSource::Owned => Kind::Owned(Origin::new(store)?),
            TableSource::Parameter => Kind::Parameter,
        };
        let members = Members::new(store, relations, key, Some(key));
        Ok(Self::install(store, key, order, kind, members, collect))
    }

    /// Installs a subset on its parent's relation graph.
    pub fn subset(
        store: &mut Store,
        parent: Members,
        key: Key,
        order: TableOrder,
        collect: impl Fn(&T, &Flow, Ref, &mut Facts) + Send + Sync + 'static,
    ) -> Self {
        Self::install(store, key, order, Kind::Subset, parent, collect)
    }

    fn install(
        store: &mut Store,
        key: Key,
        order: TableOrder,
        kind: Kind,
        members: Members,
        collect: impl Fn(&T, &Flow, Ref, &mut Facts) + Send + Sync + 'static,
    ) -> Self {
        let relations = members.relations;
        let owned = match kind {
            Kind::Owned(origin) => Some(origin.unissued()),
            _ => None,
        };
        let table = Self {
            rows: store.slot(Rows::new(owned)),
            kind,
            order: match order {
                TableOrder::Set => None,
                TableOrder::Seq => {
                    let order = Order::new(store, relations, key, owned);
                    relations.register_order(store, key, order);
                    Some(order)
                }
            },
            members,
            key,
            #[cfg(debug_assertions)]
            observe: None,
        };
        let remove = move |flow: &mut Flow<'static>, id| table.erase(flow, id);
        members.register(
            store,
            table.rows.index,
            move |flow, id, facts| match table.entry(flow, id) {
                Some(Entry::Reserved) => facts.missing(key, RowRef::row(key, id)),
                Some(Entry::Filled(row)) => {
                    if matches!(kind, Kind::Subset) {
                        members.subset(facts, key, id);
                    } else {
                        facts.member_of(key);
                    }
                    collect(row, flow, id, facts);
                }
                None => {}
            },
            matches!(kind, Kind::Subset).then(|| Arc::new(remove) as _),
        );
        table
    }

    #[cfg(debug_assertions)]
    pub fn observe_wire(mut self, sets: &'static [&'static str]) -> Self
    where
        T: crate::wire::Wire,
    {
        self.observe = Some(crate::siblings::Observe::new(
            crate::wire::compare_value,
            sets,
        ));
        self
    }

    /// This table's allocating origin, if it owns identities.
    pub fn origin(self) -> Option<Origin> {
        match self.kind {
            Kind::Owned(origin) => Some(origin),
            _ => None,
        }
    }

    pub fn members(self) -> Members {
        self.members
    }

    pub fn tx<'a>(self, flow: &'a mut Flow<'static>) -> TableTx<'a, T> {
        TableAccess { table: self, flow }
    }

    pub fn read<'a>(self, flow: &'a Flow<'a>) -> TableRead<'a, T> {
        TableAccess { table: self, flow }
    }

    pub fn get<'a>(self, flow: &'a Flow<'_>, id: Ref) -> Option<&'a T> {
        match self.entry(flow, id)? {
            Entry::Filled(row) => Some(row),
            Entry::Reserved => None,
        }
    }

    fn entry<'a>(self, flow: &'a Flow<'_>, id: Ref) -> Option<&'a Entry<T>> {
        flow.slot(self.rows)?.get(id)
    }

    fn put(self, flow: &mut Flow<'static>, id: Ref, entry: Option<Entry<T>>, _assigned: bool) {
        #[cfg(debug_assertions)]
        if flow.watch_writes {
            let encode = |row: &T| crate::siblings::Observe::row(self.observe, row);
            let before = self.get(flow, id).map(encode);
            let after = match &entry {
                Some(Entry::Filled(row)) => Some(encode(row)),
                _ => None,
            };
            if _assigned && let Some(after) = &after {
                flow.assign_row(self.members.relations, self.key, Some(id), after);
            }
            flow.row_writes(self.members.relations, self.key, Some(id), before, after);
        }
        flow.replace_at(
            self.rows,
            self.members.relations,
            Write::Row {
                id,
                was_present: self.get(flow, id).is_some(),
            },
            entry,
            move |rows, entry| rows.replace(id, entry),
        );
    }

    #[cfg(test)]
    pub(crate) fn replace_unrecorded(self, flow: &mut Flow<'static>, id: Ref, row: T) {
        assert!(self.get(flow, id).is_some());
        flow.slot_mut(self.rows)
            .unwrap()
            .replace(id, Some(Entry::Filled(row)));
    }

    fn erase(self, flow: &mut Flow<'static>, id: Ref) {
        if self.entry(flow, id).is_some() {
            self.put(flow, id, None, false);
        }
        if let Some(order) = self.order {
            order.remove(flow, id);
        }
    }
}

/// A flow's write access to a table.
pub type TableTx<'a, T> = TableAccess<T, &'a mut Flow<'static>>;

/// A flow's read access to a table.
pub type TableRead<'a, T> = TableAccess<T, &'a Flow<'a>>;

pub struct TableAccess<T, F> {
    table: Table<T>,
    flow: F,
}

impl<T: Send + Sync + 'static> TableTx<'_, T> {
    pub fn add(&mut self, row: T) -> Ref {
        let id = self.allocate();
        if !id.is_unissued() {
            self.set(id, row);
        }
        id
    }

    pub fn reserve(&mut self) -> Ref {
        let id = self.allocate();
        if !id.is_unissued() {
            self.table.put(self.flow, id, Some(Entry::Reserved), false);
            self.table.members.refresh(self.flow, id);
        }
        id
    }

    fn allocate(&mut self) -> Ref {
        if let Kind::Owned(origin) = self.table.kind {
            origin
                .allocate(self.flow)
                .unwrap_or_else(|_| origin.unissued())
        } else {
            self.flow.fault(Fault::at(
                FaultKind::NoReservation,
                self.table.key.declaration(),
            ));
            Ref::unissued(self.table.rows.namespace, 0)
        }
    }

    fn reject_unissued(&mut self, id: Ref) -> bool {
        if id.is_unissued() {
            self.flow.missing_member(self.table.key, Some(id));
        }
        id.is_unissued()
    }

    pub fn fill(&mut self, id: Ref, row: T) {
        if self.reject_unissued(id) {
            return;
        }
        if matches!(self.table.entry(self.flow, id), Some(Entry::Reserved)) {
            self.set(id, row);
        } else {
            let key = self.table.key;
            self.flow.fault(Fault::new(
                FaultKind::NoReservation,
                key.declaration(),
                vec![RowRef::row(key, id)],
            ));
        }
    }

    pub fn set(&mut self, id: Ref, row: T) {
        self.write(id, row, true);
    }

    pub(crate) fn update_row(&mut self, id: Ref, row: T) {
        self.write(id, row, false);
    }

    fn write(&mut self, id: Ref, row: T, assigned: bool) {
        if self.reject_unissued(id) {
            return;
        }
        if self.flow.durable
            && let Some(origin) = self.table.origin()
            && !origin.covers(self.flow, id)
        {
            self.flow.missing_member(self.table.key, Some(id));
            return;
        }
        if let Some(order) = self.table.order
            && !self.contains(id)
        {
            order.append(self.flow, id);
        }
        self.table
            .put(self.flow, id, Some(Entry::Filled(row)), assigned);
        self.table.members.refresh(self.flow, id);
    }

    pub fn move_before(&mut self, id: Ref, before: Ref) -> bool {
        if self.reject_unissued(id) || self.reject_unissued(before) {
            return false;
        }
        self.table
            .order
            .is_some_and(|order| order.move_before(self.flow, id, before))
    }

    pub fn remove(&mut self, id: Ref) -> bool {
        if self.reject_unissued(id) || !self.contains(id) {
            return false;
        }
        if !matches!(self.table.kind, Kind::Subset) {
            self.table.members.remove_subsets(self.flow, id);
        }
        self.table.erase(self.flow, id);
        self.table.members.refresh(self.flow, id);
        true
    }

    pub fn find_parts(&mut self, key: Key, parts: Vec<KeyPart>) -> Option<Ref> {
        self.table.members.find(self.flow, key, parts)
    }
}

impl<T: Send + Sync + 'static> TableRead<'_, T> {
    pub fn find_parts(&self, key: Key, parts: Vec<KeyPart>) -> Option<Ref> {
        self.table
            .members
            .relations
            .find_unique(self.flow, key, None, parts)?
            .id()
    }
}

impl<T: Send + Sync + 'static, F: crate::flow::FlowAccess> TableAccess<T, F> {
    pub fn get(&self, id: Ref) -> Option<&T> {
        self.table.get(self.flow.flow(), id)
    }

    pub fn contains(&self, id: Ref) -> bool {
        self.get(id).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = Ref> + '_ {
        let order = self.table.order;
        order
            .into_iter()
            .flat_map(|order| order.iter(self.flow.flow()))
            .chain(
                order
                    .is_none()
                    .then(|| self.members(self.table.key))
                    .into_iter()
                    .flatten(),
            )
    }

    /// Returns the supplied members in sequence order.
    pub fn in_order(&self, ids: impl Iterator<Item = Ref>) -> impl Iterator<Item = Ref> {
        self.table
            .order
            .map(|order| order.sorted(self.flow.flow(), ids, MatchOrder::Unspecified))
            .into_iter()
            .flatten()
    }

    pub fn members(&self, key: Key) -> impl Iterator<Item = Ref> + '_ {
        self.table.members.relations.members(self.flow.flow(), key)
    }

    pub fn by_field(
        &self,
        target_set: Option<Key>,
        declaration: &'static str,
        id: Ref,
    ) -> impl Iterator<Item = Ref> + '_ {
        self.table.members.relations.by_field(
            self.flow.flow(),
            self.table.key,
            target_set,
            declaration,
            id,
        )
    }
}

impl<T: Clone + Send + Sync + 'static> TableTx<'_, T> {
    /// Edits a scalar field and attributes the assigned value to the current sibling.
    pub fn assign<V: crate::wire::Wire>(
        &mut self,
        id: Ref,
        _field: &'static str,
        value: V,
        edit: impl FnOnce(&mut T, V),
    ) {
        #[cfg(debug_assertions)]
        if self.flow.watch_writes && self.contains(id) {
            self.flow.set_field(
                self.table.members.relations,
                self.table.key,
                id,
                _field,
                crate::wire::compare_value(&value),
            );
        }
        self.update(id, |row| edit(row, value));
    }

    pub fn update(&mut self, id: Ref, edit: impl FnOnce(&mut T)) {
        if let Some(mut row) = self.get(id).cloned() {
            edit(&mut row);
            self.update_row(id, row);
        } else {
            self.flow.missing_member(self.table.key, Some(id));
        }
    }
}
