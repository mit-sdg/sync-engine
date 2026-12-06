use std::{fmt::Debug, hash::Hash, rc::Rc};

use crate::{
    Count, Facts, Fault, Flow, Key, KeyPart, Members, Ref, RowRef, Store, rows::Cell,
    single::startup_only,
};

/// A singleton subset and its member's fields.
pub struct SingleSubset<T> {
    cell: Cell<(Ref, T)>,
    members: Members,
    key: Key,
    count: Count,
}

impl<T> Copy for SingleSubset<T> {}
impl<T> Clone for SingleSubset<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> SingleSubset<T> {
    pub fn new(
        store: &mut Store,
        members: Members,
        key: Key,
        count: Count,
        collect: Option<crate::members::CollectRow<T>>,
    ) -> Self {
        let single = Self {
            cell: Cell::new(store),
            members,
            key,
            count,
        };
        members.register(
            store,
            move |flow, id, facts| {
                if let Some((member, row)) = single.get(flow)
                    && *member == id
                {
                    facts.member_of(key);
                    if let Some(collect) = &collect {
                        collect(row, flow, id, facts);
                    }
                }
            },
            Some(Rc::new(move |flow, id| {
                if single.member(flow) == Some(id) {
                    single.cell.put(flow, None);
                    single.refresh_required(flow, Some(id));
                }
            })),
        );
        if count == Count::Required {
            store.on_startup(move |flow| single.refresh_required(flow, None));
        }
        single
    }

    pub fn tx(self, flow: &mut Flow) -> SingleSubsetTx<'_, T> {
        SingleSubsetTx { single: self, flow }
    }

    pub fn get(self, flow: &Flow) -> Option<&(Ref, T)> {
        self.cell.get(flow)
    }

    fn member(self, flow: &Flow) -> Option<Ref> {
        self.get(flow).map(|(id, _)| *id)
    }

    fn refresh_required(self, flow: &mut Flow, previous: Option<Ref>) {
        if self.count == Count::Required {
            let root = RowRef::singleton(self.key);
            let mut facts = Facts::new(root.clone());
            if self.get(flow).is_none() {
                facts.missing(
                    self.key,
                    previous.map_or(root, |id| RowRef::row(self.members.key, id)),
                );
            }
            self.members.relations.replace(flow, facts);
        }
    }
}

/// A flow's access to a singleton subset.
pub struct SingleSubsetTx<'a, T> {
    single: SingleSubset<T>,
    flow: &'a mut Flow,
}

impl<T: 'static> SingleSubsetTx<'_, T> {
    pub fn get(&mut self) -> Result<Ref, Fault> {
        self.single
            .cell
            .required(self.flow, self.single.key.declaration())
            .map(|(id, _)| *id)
    }

    pub fn optional(&self) -> Option<Ref> {
        self.single.member(self.flow)
    }

    pub fn try_get(&mut self) -> Option<Ref> {
        startup_only(self.flow, self.single.key).then_some(())?;
        self.optional()
    }

    pub fn required_fields(&mut self) -> Result<&T, Fault> {
        self.single
            .cell
            .required(self.flow, self.single.key.declaration())
            .map(|(_, row)| row)
    }

    pub fn fields(&self) -> Option<&T> {
        self.single.get(self.flow).map(|(_, row)| row)
    }

    pub fn set(&mut self, id: Ref, row: T) {
        let previous = self.optional();
        self.single.cell.put(self.flow, Some((id, row)));
        if let Some(previous) = previous.filter(|&previous| previous != id) {
            self.single.members.refresh(self.flow, previous);
        }
        self.single.members.refresh(self.flow, id);
        self.single.refresh_required(self.flow, None);
    }

    pub fn members(&self, key: Key) -> impl Iterator<Item = Ref> + '_ {
        self.single.members.relations.members(self.flow, key)
    }

    pub fn find<V: Clone + Eq + Hash + Debug + 'static>(
        &mut self,
        key: Key,
        value: &V,
    ) -> Option<Ref> {
        self.find_parts(key, vec![KeyPart::new(value)])
    }

    pub fn find_parts(&mut self, key: Key, parts: Vec<KeyPart>) -> Option<Ref> {
        self.single
            .members
            .relations
            .find(self.flow, key, None, parts)?
            .id()
    }

    pub fn clear(&mut self) {
        let previous = self.optional();
        self.single.cell.put(self.flow, None);
        if let Some(previous) = previous {
            self.single.members.refresh(self.flow, previous);
        }
        self.single.refresh_required(self.flow, previous);
    }
}

impl<T: Clone + 'static> SingleSubsetTx<'_, T> {
    pub fn change<O>(&mut self, edit: impl FnOnce(&mut T) -> Option<O>) -> Option<O> {
        let (id, mut row) = self.single.get(self.flow)?.clone();
        let result = edit(&mut row)?;
        self.set(id, row);
        Some(result)
    }
}
