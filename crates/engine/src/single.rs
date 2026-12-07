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
                    single.replace(flow, None, Some(id));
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
        }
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

    fn put(self, flow: &mut Flow, row: Option<T>) {
        if let Kind::Subset(members, id, _) = self.kind {
            let previous = self.get(flow).map(id);
            let next = row.as_ref().map(id);
            if let Some(id) = next.filter(|id| id.is_unissued()) {
                flow.missing_member(self.key, Some(id));
                return;
            }
            self.replace(flow, row, previous);
            for member in previous
                .filter(|&prev| Some(prev) != next)
                .into_iter()
                .chain(next)
            {
                members.refresh(flow, member);
            }
        } else {
            self.replace(flow, row, None);
        }
    }

    fn replace(self, flow: &mut Flow, row: Option<T>, previous: Option<Ref>) {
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
        self.single.put(self.flow, Some(row));
    }

    pub fn clear(&mut self) {
        self.single.put(self.flow, None);
    }
}

impl<T: 'static, F: Deref<Target = Flow>> SingleAccess<T, F> {
    pub fn get(&self) -> Option<&T> {
        self.single.get(&self.flow)
    }
}

impl<T: 'static, F: Deref<Target = Flow>> SingleAccess<(Ref, T), F> {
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
