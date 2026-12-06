use std::borrow::Borrow;

use crate::{
    Flow, Key, KeyPart, Pairs, Ref, Relations, RowRef, Sequence, Set, Single, SingleSubset, Table,
};

/// The stored row containing a collection.
pub enum RowSource<R> {
    Table(Table<R>, Ref),
    Single(Single<R>),
    Subset(SingleSubset<R>),
}

impl<R: 'static> RowSource<R> {
    fn get<'a>(&self, flow: &'a Flow) -> Option<&'a R> {
        match *self {
            Self::Table(table, id) => table.get(flow, id),
            Self::Single(single) => single.get(flow),
            Self::Subset(subset) => subset.get(flow).map(|(_, row)| row),
        }
    }

    fn set(&self, flow: &mut Flow, row: R) {
        match *self {
            Self::Table(table, id) => table.tx(flow).set(id, row),
            Self::Single(single) => single.tx(flow).set(row),
            Self::Subset(subset) => {
                if let Some(&(id, _)) = subset.get(flow) {
                    subset.tx(flow).set((id, row));
                }
            }
        }
    }

    fn key(&self) -> Key {
        match *self {
            Self::Table(table, _) => table.key,
            Self::Single(single) => single.key,
            Self::Subset(subset) => subset.key,
        }
    }

    fn owner(&self, flow: &Flow) -> Option<(Relations, RowRef)> {
        let key = self.key();
        Some(match *self {
            Self::Table(table, id) => (table.members().relations, RowRef::row(key, id)),
            Self::Single(single) => (single.relations, RowRef::singleton(key)),
            Self::Subset(subset) => (subset.relations, RowRef::row(key, subset.get(flow)?.0)),
        })
    }
}

/// A flow's access to a set, seq, or pairs projected from a stored row.
pub struct FieldTx<'a, R, C, K = ()> {
    flow: &'a mut Flow,
    row: RowSource<R>,
    keys: K,
    read: for<'r> fn(&'r R, &K) -> Option<&'r C>,
    write: for<'r> fn(&'r mut R, &K) -> Option<&'r mut C>,
}

impl<'a, R: Clone + 'static, C, K> FieldTx<'a, R, C, K> {
    pub fn new(
        flow: &'a mut Flow,
        row: RowSource<R>,
        keys: K,
        read: for<'r> fn(&'r R, &K) -> Option<&'r C>,
        write: for<'r> fn(&'r mut R, &K) -> Option<&'r mut C>,
    ) -> Self {
        match row {
            RowSource::Single(single) => single.check_required(flow),
            RowSource::Subset(subset) => subset.check_required(flow),
            RowSource::Table(..) => (),
        }
        Self {
            flow,
            row,
            keys,
            read,
            write,
        }
    }

    fn collection(&self) -> Option<&C> {
        (self.read)(self.row.get(self.flow)?, &self.keys)
    }

    fn change<O>(&mut self, edit: impl FnOnce(&mut C) -> O) -> Option<O> {
        // A collection edit clones the row for now.
        if let Some(mut row) = self.row.get(self.flow).cloned()
            && let Some(collection) = (self.write)(&mut row, &self.keys)
        {
            let result = edit(collection);
            self.row.set(self.flow, row);
            Some(result)
        } else {
            let id = match self.row {
                RowSource::Table(_, id) => Some(id),
                _ => None,
            };
            self.flow.missing_member(self.row.key(), id);
            None
        }
    }
}

impl<R: Clone + 'static, T, K> FieldTx<'_, R, Sequence<T>, K> {
    pub fn append(&mut self, element: T) {
        self.change(|seq| seq.append(element));
    }

    #[must_use]
    pub fn move_before(&mut self, position: usize, before: usize) -> bool {
        self.change(|seq| seq.move_before(position, before))
            .unwrap_or(false)
    }

    pub fn remove(&mut self, position: usize) -> Option<T> {
        self.change(|seq| seq.remove(position)).flatten()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.collection().into_iter().flat_map(Sequence::iter)
    }
}

impl<R: Clone + 'static, T: Eq, K> FieldTx<'_, R, Set<T>, K> {
    #[must_use]
    pub fn add(&mut self, element: T) -> bool {
        self.change(|set| set.insert(element)).unwrap_or(false)
    }

    #[must_use]
    pub fn remove(&mut self, element: impl Borrow<T>) -> bool {
        self.change(|set| set.remove(element.borrow()))
            .unwrap_or(false)
    }

    pub fn contains(&self, element: impl Borrow<T>) -> bool {
        self.collection()
            .is_some_and(|set| set.contains(element.borrow()))
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.collection().into_iter().flat_map(Set::iter)
    }
}

impl<R: Clone + 'static, K: Eq, V: PairRow, A> FieldTx<'_, R, Pairs<K, V>, A> {
    #[must_use]
    pub fn set(&mut self, element: K, fields: V) -> bool {
        self.change(|pairs| pairs.set(element, fields).is_none())
            .unwrap_or(false)
    }

    #[must_use]
    pub fn remove(&mut self, element: impl Borrow<K>) -> bool {
        self.change(|pairs| pairs.remove(element.borrow()))
            .flatten()
            .is_some()
    }

    pub fn get(&self, element: impl Borrow<K>) -> Option<V::View<'_>> {
        self.collection()?.get(element.borrow()).map(PairRow::view)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, V::View<'_>)> {
        self.collection()
            .into_iter()
            .flat_map(Pairs::iter)
            .map(|(key, row)| (key, row.view()))
    }

    pub fn find_pair(
        &mut self,
        key: Key,
        parts: Vec<KeyPart>,
        path: impl FnOnce(RowRef, &A) -> RowRef,
    ) -> Option<K>
    where
        K: Clone + 'static,
    {
        let (relations, owner) = self.row.owner(self.flow)?;
        relations
            .find(self.flow, key, Some(path(owner, &self.keys)), parts)?
            .element()
    }
}

/// The read view of a pair's fields.
pub trait PairRow {
    type View<'a>
    where
        Self: 'a;
    fn view(&self) -> Self::View<'_>;
}

impl PairRow for () {
    type View<'a> = ();
    fn view(&self) {}
}
