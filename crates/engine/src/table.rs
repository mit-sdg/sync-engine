use std::{hash::Hash, rc::Rc};

use crate::{
    Facts, Fault, FaultKind, Flow, Key, KeyPart, Members, Origin, Ref, Relations, Row, RowRef,
    Store, rows::Rows, sequence::Order,
};

/// Whether a block stores set membership or sequence order.
pub enum TableOrder {
    Set,
    Seq,
}

enum Slot<T> {
    Reserved,
    Filled(T),
}

/// A set or sequence of rows keyed by member identity.
pub struct Table<T> {
    rows: Rows<Slot<T>>,
    origin: Option<Origin>,
    order: Option<Order>,
    members: Members,
    key: Key,
}

impl<T> Copy for Table<T> {}
impl<T> Clone for Table<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Row + 'static> Table<T> {
    pub fn owned(
        store: &mut Store,
        relations: Relations,
        key: Key,
        order: TableOrder,
    ) -> Result<Self, Fault> {
        let origin = Origin::new(store)?;
        Ok(Self::base(store, relations, key, order, Some(origin)))
    }

    pub fn keyed(store: &mut Store, relations: Relations, key: Key, order: TableOrder) -> Self {
        Self::base(store, relations, key, order, None)
    }

    fn base(
        store: &mut Store,
        relations: Relations,
        key: Key,
        order: TableOrder,
        origin: Option<Origin>,
    ) -> Self {
        let members = Members::new(store, relations, key);
        Self::install(store, members, key, order, origin, |row, _, _, facts| {
            row.facts(facts)
        })
    }
}

impl<T: 'static> Table<T> {
    pub fn subset(
        store: &mut Store,
        members: Members,
        key: Key,
        order: TableOrder,
        collect: impl Fn(&T, &Flow, Ref, &mut Facts) + 'static,
    ) -> Self {
        Self::install(store, members, key, order, None, collect)
    }

    fn install(
        store: &mut Store,
        members: Members,
        key: Key,
        order: TableOrder,
        origin: Option<Origin>,
        collect: impl Fn(&T, &Flow, Ref, &mut Facts) + 'static,
    ) -> Self {
        let table = Self {
            rows: Rows::new(store),
            origin,
            order: match order {
                TableOrder::Set => None,
                TableOrder::Seq => Some(Order::new(store)),
            },
            members,
            key,
        };
        let remove = move |flow: &mut Flow, id| table.erase(flow, id);
        members.register(
            store,
            move |flow, id, facts| match table.rows.get(flow, id) {
                Some(Slot::Reserved) => facts.missing(key, RowRef::row(key, id)),
                Some(Slot::Filled(row)) => {
                    facts.member_of(key);
                    collect(row, flow, id, facts);
                }
                None => {}
            },
            (key != members.key).then(|| Rc::new(remove) as _),
        );
        table
    }

    pub fn members(self) -> Members {
        self.members
    }

    pub fn tx(self, flow: &mut Flow) -> TableTx<'_, T> {
        TableTx { table: self, flow }
    }

    pub fn get(self, flow: &Flow, id: Ref) -> Option<&T> {
        match self.rows.get(flow, id)? {
            Slot::Filled(row) => Some(row),
            Slot::Reserved => None,
        }
    }

    fn erase(self, flow: &mut Flow, id: Ref) {
        self.rows.put(flow, id, None);
        if let Some(order) = self.order {
            order.remove(flow, id);
        }
    }
}

/// A flow's access to a table.
pub struct TableTx<'a, T> {
    table: Table<T>,
    flow: &'a mut Flow,
}

impl<T: 'static> TableTx<'_, T> {
    pub fn add(&mut self, row: T) -> Ref {
        let id = self.allocate();
        self.set(id, row);
        id
    }

    pub fn reserve(&mut self) -> Ref {
        let id = self.allocate();
        self.table.rows.put(self.flow, id, Some(Slot::Reserved));
        self.table.members.refresh(self.flow, id);
        id
    }

    fn allocate(&mut self) -> Ref {
        if let Some(origin) = self.table.origin {
            origin.allocate(self.flow)
        } else {
            self.flow.fault(Fault::new(
                FaultKind::NoReservation,
                self.table.key.declaration(),
                vec![],
            ));
            Ref::INVALID
        }
    }

    pub fn fill(&mut self, id: Ref, row: T) {
        if matches!(self.table.rows.get(self.flow, id), Some(Slot::Reserved)) {
            self.set(id, row);
        } else {
            self.fault(FaultKind::NoReservation, id);
        }
    }

    pub fn set(&mut self, id: Ref, row: T) {
        self.table.rows.put(self.flow, id, Some(Slot::Filled(row)));
        if let Some(order) = self.table.order {
            order.append(self.flow, id);
        }
        self.table.members.refresh(self.flow, id);
    }

    pub fn get(&self, id: Ref) -> Option<&T> {
        self.table.get(self.flow, id)
    }

    pub fn contains(&self, id: Ref) -> bool {
        self.get(id).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = Ref> + '_ {
        let order = self.table.order;
        order
            .into_iter()
            .flat_map(|order| order.iter(self.flow))
            .chain(
                order
                    .is_none()
                    .then(|| self.members(self.table.key))
                    .into_iter()
                    .flatten(),
            )
    }

    pub fn members(&self, key: Key) -> impl Iterator<Item = Ref> + '_ {
        self.table.members.relations.members(self.flow, key)
    }

    pub fn move_before(&mut self, id: Ref, before: Ref) -> bool {
        self.table
            .order
            .is_some_and(|order| order.move_before(self.flow, id, before))
    }

    pub fn remove(&mut self, id: Ref) -> bool {
        if !self.contains(id) {
            return false;
        }
        if self.table.origin.is_some() {
            self.table.members.remove_subsets(self.flow, id);
        }
        self.table.erase(self.flow, id);
        self.table.members.refresh(self.flow, id);
        true
    }

    pub fn find<V: Clone + Eq + Hash + 'static>(&mut self, key: Key, value: &V) -> Option<Ref> {
        self.find_parts(key, vec![KeyPart::new(value)])
    }

    pub fn find_parts(&mut self, key: Key, parts: Vec<KeyPart>) -> Option<Ref> {
        self.table
            .members
            .relations
            .find(self.flow, key, None, parts)?
            .id()
    }

    fn fault(&mut self, kind: FaultKind, id: Ref) {
        self.flow.fault(Fault::new(
            kind,
            self.table.key.declaration(),
            vec![RowRef::member(id)],
        ));
    }
}

impl<T: Clone + 'static> TableTx<'_, T> {
    pub fn update(&mut self, id: Ref, edit: impl FnOnce(&mut T)) {
        if self
            .change(id, |row| {
                edit(row);
                Some(())
            })
            .is_none()
        {
            self.fault(FaultKind::MissingMember, id);
        }
    }

    pub fn change<O>(&mut self, id: Ref, edit: impl FnOnce(&mut T) -> Option<O>) -> Option<O> {
        let mut row = self.get(id)?.clone();
        let result = edit(&mut row)?;
        self.set(id, row);
        Some(result)
    }
}
