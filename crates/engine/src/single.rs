use std::sync::Arc;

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

impl<T: Send + Sync + 'static> SingleSubset<T> {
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

    pub fn persist_subset(self, store: &mut Store, name: &str)
    where
        T: crate::wire::Wire + PartialEq,
    {
        use crate::wire::{BadInput, Value};

        self.persist_with(
            store,
            name,
            |(id, row), wire| {
                Ok(Value::List(vec![
                    Value::String(wire.persisted_name(*id)?),
                    crate::wire::encode_stored(row, wire)?,
                ]))
            },
            |value, wire| {
                let [Value::String(id), row] = value.as_list()? else {
                    return Err(BadInput::Expected("singleton subset identity and row"));
                };
                Ok((wire.persisted_identity(id)?, T::decode(row, wire)?))
            },
        );
    }

    pub fn subset(
        store: &mut Store,
        members: Members,
        key: Key,
        count: Count,
        collect: impl Fn(&T, &Flow, Ref, &mut Facts) + Send + Sync + 'static,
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
            single.cell.index,
            move |flow, id, facts| {
                if let Some((member, row)) = single.get(flow)
                    && *member == id
                {
                    members.subset(facts, key, id);
                    collect(row, flow, id, facts);
                }
            },
            Some(Arc::new(move |flow, id| {
                if single.get(flow).is_some_and(|row| row.0 == id) {
                    single.replace(flow, None, Some(id), false);
                }
            })),
        );
        single
    }
}

impl<T: Send + Sync + 'static> Single<T> {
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

    pub fn persist(self, store: &mut Store, name: &str)
    where
        T: crate::wire::Wire + PartialEq,
    {
        self.persist_with(store, name, crate::wire::encode_stored, T::decode);
    }

    fn persist_with(
        self,
        store: &mut Store,
        name: &str,
        encode: impl Fn(&T, &crate::wire::WireCx) -> Result<crate::wire::Value, crate::wire::BadInput>
        + Send
        + Sync
        + 'static,
        decode: impl Fn(&crate::wire::Value, &crate::wire::WireCx) -> Result<T, crate::wire::BadInput>
        + Send
        + Sync
        + 'static,
    ) {
        use crate::{
            persistence::{Change, Storage},
            wire::BadInput,
        };

        let block = name.to_owned();
        let mut storage = Storage::new(
            name,
            self.cell.index,
            None,
            move |flow, wire, selection, out| {
                if selection.selected(self.cell.index) {
                    out.push(Change::Singleton {
                        block: block.clone(),
                        value: self.get(flow).map(|row| encode(row, wire)).transpose()?,
                    });
                }
                Ok(())
            },
            move |flow, wire, change| {
                let Change::Singleton { value, .. } = change else {
                    return Err(BadInput::Expected("a singleton change"));
                };
                self.put(
                    flow,
                    value
                        .as_ref()
                        .map(|value| decode(value, wire))
                        .transpose()?,
                    false,
                );
                Ok(())
            },
        );
        if let Kind::Subset(_, _, Count::Required) = self.kind {
            storage.new_requirement = Some((self.relations, self.key));
        }
        store.register_storage(storage);
    }

    pub fn tx<'a>(self, flow: &'a mut Flow<'static>) -> SingleTx<'a, T> {
        SingleAccess { single: self, flow }
    }

    pub fn read<'a>(self, flow: &'a Flow<'a>) -> SingleRead<'a, T> {
        SingleAccess { single: self, flow }
    }

    pub fn get<'a>(self, flow: &'a Flow<'_>) -> Option<&'a T> {
        flow.slot(self.cell)?.as_ref()
    }

    fn put(self, flow: &mut Flow<'static>, row: Option<T>, assigned: bool) {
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

    fn replace(
        self,
        flow: &mut Flow<'static>,
        row: Option<T>,
        previous: Option<Ref>,
        _assigned: bool,
    ) {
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

    fn refresh(self, flow: &mut Flow<'static>, previous: Option<Ref>) {
        let mut facts = Facts::new(RowRef::singleton(self.key), self.cell.index);
        match (self.get(flow), self.kind) {
            (Some(row), Kind::Row(collect)) => collect(row, &mut facts),
            (None, Kind::Subset(_, _, Count::Required)) => facts = self.missing(previous),
            _ => {}
        }
        self.relations.replace(flow, facts);
    }

    fn missing(self, previous: Option<Ref>) -> Facts {
        let root = RowRef::singleton(self.key);
        let mut facts = Facts::new(root.clone(), self.cell.index);
        facts.missing(
            self.key,
            previous.map_or(root, |id| RowRef::row(self.key, id)),
        );
        facts
    }
}

pub type SingleTx<'a, T> = SingleAccess<T, &'a mut Flow<'static>>;
pub type SingleRead<'a, T> = SingleAccess<T, &'a Flow<'a>>;

pub struct SingleAccess<T, F> {
    single: Single<T>,
    flow: F,
}

impl<T: Send + Sync + 'static> SingleTx<'_, T> {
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

impl<T: Send + Sync + 'static, F: crate::flow::FlowAccess> SingleAccess<T, F> {
    pub fn get(&self) -> Option<&T> {
        self.single.get(self.flow.flow())
    }
}

impl<T: Send + Sync + 'static, F: crate::flow::FlowAccess> SingleAccess<(Ref, T), F> {
    pub fn required_identity(&self) -> Ref {
        self.get().map_or_else(
            || {
                self.flow.flow().fault(crate::Fault::at(
                    crate::FaultKind::UnsetAtStartup,
                    self.single.key.declaration(),
                ));
                Ref::unissued(self.flow.flow().slots.namespace, 0)
            },
            |(id, _)| *id,
        )
    }

    pub fn members(&self, key: Key) -> impl Iterator<Item = Ref> + '_ {
        self.single.relations.members(self.flow.flow(), key)
    }
}

impl<T: Send + Sync + 'static> SingleSubsetRead<'_, T> {
    pub fn find_parts(&self, key: Key, parts: Vec<KeyPart>) -> Option<Ref> {
        self.single
            .relations
            .find_unique(self.flow, key, None, parts)?
            .id()
    }
}

impl<T: Send + Sync + 'static> SingleSubsetTx<'_, T> {
    pub fn find_parts(&mut self, key: Key, parts: Vec<KeyPart>) -> Option<Ref> {
        self.single
            .relations
            .find(self.flow, key, None, parts)?
            .id()
    }
}
