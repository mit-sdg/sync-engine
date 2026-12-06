use std::{fmt::Debug, hash::Hash, rc::Rc};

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
    kind: Kind,
    order: Option<Order>,
    members: Members,
    key: Key,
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

impl<T: Row + 'static> Table<T> {
    pub fn owned(
        store: &mut Store,
        relations: Relations,
        key: Key,
        order: TableOrder,
    ) -> Result<Self, Fault> {
        let origin = Origin::new(store)?;
        Ok(Self::base(
            store,
            relations,
            key,
            order,
            Kind::Owned(origin),
        ))
    }

    pub fn keyed(store: &mut Store, relations: Relations, key: Key, order: TableOrder) -> Self {
        Self::base(store, relations, key, order, Kind::Parameter)
    }

    fn base(
        store: &mut Store,
        relations: Relations,
        key: Key,
        order: TableOrder,
        kind: Kind,
    ) -> Self {
        let members = Members::new(store, relations, key);
        Self::install(store, members, key, order, kind, |row, _, _, facts| {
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
        collect: Option<crate::members::CollectRow<T>>,
    ) -> Self {
        Self::install(
            store,
            members,
            key,
            order,
            Kind::Subset,
            move |row, flow, id, facts| {
                if let Some(collect) = &collect {
                    collect(row, flow, id, facts);
                }
            },
        )
    }

    fn install(
        store: &mut Store,
        members: Members,
        key: Key,
        order: TableOrder,
        kind: Kind,
        collect: impl Fn(&T, &Flow, Ref, &mut Facts) + 'static,
    ) -> Self {
        let table = Self {
            rows: Rows::new(store),
            kind,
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
            matches!(kind, Kind::Subset).then(|| Rc::new(remove) as _),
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
        if let Kind::Owned(origin) = self.table.kind {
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
        if !matches!(self.table.kind, Kind::Subset) {
            self.table.members.remove_subsets(self.flow, id);
        }
        self.table.erase(self.flow, id);
        self.table.members.refresh(self.flow, id);
        true
    }

    pub fn find<V: Clone + Eq + Hash + Debug + 'static>(
        &mut self,
        key: Key,
        value: &V,
    ) -> Option<Ref> {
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
            vec![RowRef::row(self.table.key, id)],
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
            self.flow.missing_member(self.table.key, Some(id));
        }
    }

    pub fn change<O>(&mut self, id: Ref, edit: impl FnOnce(&mut T) -> Option<O>) -> Option<O> {
        // A collection edit clones the row for now.
        let mut row = self.get(id)?.clone();
        let result = edit(&mut row)?;
        self.set(id, row);
        Some(result)
    }
}
