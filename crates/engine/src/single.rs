use std::{ops::Deref, rc::Rc};

use crate::{Facts, Flow, Key, KeyPart, Members, Ref, Relations, RowRef, Store, flow::Slot};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Required,
    Optional,
}

enum Kind<T> {
    Row(fn(&T, &mut Facts)),
    Subset(Members, fn(&T) -> Ref, Count),
}

impl<T> Copy for Kind<T> {}
impl<T> Clone for Kind<T> {
    fn clone(&self) -> Self {
        *self
    }
}

/// A singleton row.
pub struct Single<T> {
    cell: Slot<Option<T>>,
    pub(crate) relations: Relations,
    pub(crate) key: Key,
    kind: Kind<T>,
    #[cfg(debug_assertions)]
    observe: Option<crate::siblings::Observe<T>>,
}

impl<T> Copy for Single<T> {}
impl<T> Clone for Single<T> {
    fn clone(&self) -> Self {
        *self
    }
}

pub type SingleSubset<T> = Single<(Ref, T)>;
pub type SingleSubsetTx<'a, T> = SingleTx<'a, (Ref, T)>;
pub type SingleSubsetRead<'a, T> = SingleRead<'a, (Ref, T)>;

impl<T: 'static> SingleSubset<T> {
    #[cfg(debug_assertions)]
    pub fn observe_subset_wire(mut self, sets: &'static [&'static str]) -> Self
    where
        T: crate::wire::Wire,
    {
        self.observe = Some(crate::siblings::Observe::new(
            |row| crate::wire::compare_value(&row.1),
            sets,
        ));
        self
    }

    pub fn subset(
        store: &mut Store,
        members: Members,
        key: Key,
        count: Count,
        collect: impl Fn(&T, &Flow, Ref, &mut Facts) + 'static,
    ) -> Self {
        let single = Self::install(
            store,
            members.relations,
            key,
            Kind::Subset(members, |row| row.0, count),
        );
        if count == Count::Required {
            single.relations.install(store, single.missing(None));
        }
        members.register(
            store,
            move |flow, id, facts| {
                if let Some((member, row)) = single.get(flow)
                    && *member == id
                {
                    members.subset(facts, key, id);
                    collect(row, flow, id, facts);
                }
            },
            Some(Rc::new(move |flow, id| {
                if single.get(flow).is_some_and(|row| row.0 == id) {
                    single.replace(flow, None, Some(id), false);
                }
            })),
        );
        single
    }
}

impl<T: 'static> Single<T> {
    pub fn new(
        store: &mut Store,
        relations: Relations,
        key: Key,
        collect: fn(&T, &mut Facts),
    ) -> Self {
        Self::install(store, relations, key, Kind::Row(collect))
    }

    fn install(store: &mut Store, relations: Relations, key: Key, kind: Kind<T>) -> Self {
        Self {
            cell: store.slot(None),
            relations,
            key,
            kind,
            #[cfg(debug_assertions)]
            observe: None,
        }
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

    pub fn tx(self, flow: &mut Flow) -> SingleTx<'_, T> {
        SingleAccess { single: self, flow }
    }

    pub fn read(self, flow: &Flow) -> SingleRead<'_, T> {
        SingleAccess { single: self, flow }
    }

    pub fn get(self, flow: &Flow) -> Option<&T> {
        flow.slot(self.cell)?.as_ref()
    }

    fn put(self, flow: &mut Flow, row: Option<T>, assigned: bool) {
        if let Kind::Subset(members, id, _) = self.kind {
            let previous = self.get(flow).map(id);
            let next = row.as_ref().map(id);
            if let Some(id) = next.filter(|id| id.is_unissued()) {
                flow.missing_member(self.key, Some(id));
                return;
            }
            self.replace(flow, row, previous, assigned);
            for member in previous
                .filter(|&prev| Some(prev) != next)
                .into_iter()
                .chain(next)
            {
                members.refresh(flow, member);
            }
        } else {
            self.replace(flow, row, None, assigned);
        }
    }

    fn replace(self, flow: &mut Flow, row: Option<T>, previous: Option<Ref>, _assigned: bool) {
        #[cfg(debug_assertions)]
        if flow.watch_writes {
            let encode = |row: &T| crate::siblings::Observe::row(self.observe, row);
            let before = self.get(flow).map(encode);
            let after = row.as_ref().map(encode);
            if let Kind::Subset(_, id, _) = self.kind {
                let next = row.as_ref().map(id);
                if _assigned && let Some(after) = &after {
                    flow.assign_row(self.relations, self.key, next, after);
                }
                if previous != next {
                    flow.row_writes(self.relations, self.key, previous, before, None);
                    flow.row_writes(self.relations, self.key, next, None, after);
                } else {
                    flow.row_writes(self.relations, self.key, previous, before, after);
                }
            } else {
                if _assigned && let Some(after) = &after {
                    flow.assign_row(self.relations, self.key, None, after);
                }
                flow.row_writes(self.relations, self.key, None, before, after);
            }
        }
        flow.replace(self.cell, self.relations, row, std::mem::replace);
        self.refresh(flow, previous);
    }

    fn refresh(self, flow: &mut Flow, previous: Option<Ref>) {
        let mut facts = Facts::new(RowRef::singleton(self.key));
        match (self.get(flow), self.kind) {
            (Some(row), Kind::Row(collect)) => collect(row, &mut facts),
            (None, Kind::Subset(_, _, Count::Required)) => facts = self.missing(previous),
            _ => {}
        }
        self.relations.replace(flow, facts);
    }

    fn missing(self, previous: Option<Ref>) -> Facts {
        let root = RowRef::singleton(self.key);
        let mut facts = Facts::new(root.clone());
        facts.missing(
            self.key,
            previous.map_or(root, |id| RowRef::row(self.key, id)),
        );
        facts
    }
}

pub type SingleTx<'a, T> = SingleAccess<T, &'a mut Flow>;
pub type SingleRead<'a, T> = SingleAccess<T, &'a Flow>;

pub struct SingleAccess<T, F> {
    single: Single<T>,
    flow: F,
}

impl<T: 'static> SingleTx<'_, T> {
    pub fn set(&mut self, row: T) {
        self.single.put(self.flow, Some(row), true);
    }

    pub(crate) fn update_row(&mut self, row: T) {
        self.single.put(self.flow, Some(row), false);
    }

    pub fn clear(&mut self) {
        self.single.put(self.flow, None, false);
    }
}

impl<T: 'static, F: Deref<Target = Flow>> SingleAccess<T, F> {
    pub fn get(&self) -> Option<&T> {
        self.single.get(&self.flow)
    }
}

impl<T: 'static, F: Deref<Target = Flow>> SingleAccess<(Ref, T), F> {
    pub fn required_identity(&self) -> Ref {
        self.get().map_or_else(
            || {
                self.flow.fault(crate::Fault::at(
                    crate::FaultKind::UnsetAtStartup,
                    self.single.key.declaration(),
                ));
                Ref::unissued(self.flow.slots.namespace, 0)
            },
            |(id, _)| *id,
        )
    }

    pub fn members(&self, key: Key) -> impl Iterator<Item = Ref> + '_ {
        self.single.relations.members(&self.flow, key)
    }
}

impl<T: 'static> SingleSubsetRead<'_, T> {
    pub fn find_parts(&self, key: Key, parts: Vec<KeyPart>) -> Option<Ref> {
        self.single
            .relations
            .find_unique(self.flow, key, None, parts)?
            .id()
    }
}

impl<T: 'static> SingleSubsetTx<'_, T> {
    pub fn find_parts(&mut self, key: Key, parts: Vec<KeyPart>) -> Option<Ref> {
        self.single
            .relations
            .find(self.flow, key, None, parts)?
            .id()
    }
}
