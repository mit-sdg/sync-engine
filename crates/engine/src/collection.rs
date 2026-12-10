use std::borrow::Borrow;

use crate::{
    Flow, Key, KeyPart, Pairs, Ref, Relations, Required, RowRef, Sequence, Set, Single,
    SingleSubset, Table,
};

/// The stored row containing a collection.
pub enum RowSource<R> {
    Table(Table<R>, Ref),
    Single(Single<R>),
    Required(Required<R>),
    Subset(SingleSubset<R>),
}

impl<R: Send + Sync + 'static> RowSource<R> {
    fn get<'a>(&'a self, flow: &'a Flow<'_>) -> Option<&'a R> {
        match *self {
            Self::Table(table, id) => table.get(flow, id),
            Self::Single(single) => single.get(flow),
            Self::Required(ref single) => Some(single.get(flow)),
            Self::Subset(subset) => subset.get(flow).map(|(_, row)| row),
        }
    }

    fn set(&self, flow: &mut Flow<'static>, row: R) {
        match *self {
            Self::Table(table, id) => table.tx(flow).update_row(id, row),
            Self::Single(single) => single.tx(flow).update_row(row),
            Self::Required(ref single) => single.tx(flow).update_row(row),
            Self::Subset(subset) => {
                if let Some(&(id, _)) = subset.get(flow) {
                    subset.tx(flow).update_row((id, row));
                }
            }
        }
    }

    fn key(&self) -> Key {
        match *self {
            Self::Table(table, _) => table.key,
            Self::Single(single) => single.key,
            Self::Required(ref single) => single.key,
            Self::Subset(subset) => subset.key,
        }
    }

    fn owner(&self, flow: &Flow) -> Option<(Relations, RowRef)> {
        let key = self.key();
        Some(match *self {
            Self::Table(table, id) => (table.members().relations, RowRef::row(key, id)),
            Self::Single(single) => (single.relations, RowRef::singleton(key)),
            Self::Required(ref single) => (single.relations, RowRef::singleton(key)),
            Self::Subset(subset) => (subset.relations, RowRef::row(key, subset.get(flow)?.0)),
        })
    }
}

type Project<R, C, K> = for<'r> fn(&'r R, &K) -> Option<&'r C>;
type ProjectMut<R, C, K> = for<'r> fn(&'r mut R, &K) -> Option<&'r mut C>;

/// A flow's write access to a projected collection.
pub type FieldTx<'a, R, C, K = ()> =
    FieldAccess<R, C, K, &'a mut Flow<'static>, ProjectMut<R, C, K>>;

/// A flow's read access to a projected collection.
pub type FieldRead<'a, R, C, K = ()> = FieldAccess<R, C, K, &'a Flow<'a>, ()>;

pub struct FieldAccess<R, C, K, F, W> {
    flow: F,
    row: RowSource<R>,
    keys: K,
    read: Project<R, C, K>,
    write: W,
}

impl<'a, R: Clone + Send + Sync + 'static, C, K> FieldTx<'a, R, C, K> {
    pub fn new(
        flow: &'a mut Flow<'static>,
        row: RowSource<R>,
        keys: K,
        read: Project<R, C, K>,
        write: ProjectMut<R, C, K>,
    ) -> Self {
        Self {
            flow,
            row,
            keys,
            read,
            write,
        }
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

impl<'a, R: Send + Sync + 'static, C, K> FieldRead<'a, R, C, K> {
    pub fn new(flow: &'a Flow<'a>, row: RowSource<R>, keys: K, read: Project<R, C, K>) -> Self {
        Self {
            flow,
            row,
            keys,
            read,
            write: (),
        }
    }
}

impl<R: Send + Sync + 'static, C, K, F: crate::flow::FlowAccess, W> FieldAccess<R, C, K, F, W> {
    fn collection(&self) -> Option<&C> {
        (self.read)(self.row.get(self.flow.flow())?, &self.keys)
    }
}

impl<R: Clone + Send + Sync + 'static, T, K> FieldTx<'_, R, Sequence<T>, K> {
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
}

impl<R: Send + Sync + 'static, T, K, F: crate::flow::FlowAccess, W>
    FieldAccess<R, Sequence<T>, K, F, W>
{
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.collection().into_iter().flat_map(Sequence::iter)
    }
}

impl<R: Clone + Send + Sync + 'static, T: Eq, K> FieldTx<'_, R, Set<T>, K> {
    #[must_use]
    pub fn add(&mut self, element: T) -> bool {
        self.change(|set| set.insert(element)).unwrap_or(false)
    }

    #[must_use]
    pub fn remove(&mut self, element: impl Borrow<T>) -> bool {
        self.change(|set| set.remove(element.borrow()))
            .unwrap_or(false)
    }
}

impl<R: Send + Sync + 'static, T: Eq, K, F: crate::flow::FlowAccess, W>
    FieldAccess<R, Set<T>, K, F, W>
{
    pub fn contains(&self, element: impl Borrow<T>) -> bool {
        self.collection()
            .is_some_and(|set| set.contains(element.borrow()))
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.flow
            .flow()
            .set_iter(self.collection().into_iter().flat_map(Set::iter))
    }
}

impl<R: Clone + Send + Sync + 'static, K: Eq, V: PairRow, A> FieldTx<'_, R, Pairs<K, V>, A> {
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

impl<R: Send + Sync + 'static, K: Eq + Clone + 'static, V, A> FieldRead<'_, R, Pairs<K, V>, A> {
    pub fn find_pair(
        &self,
        key: Key,
        parts: Vec<KeyPart>,
        path: impl FnOnce(RowRef, &A) -> RowRef,
    ) -> Option<K> {
        let (relations, owner) = self.row.owner(self.flow)?;
        relations
            .find_unique(self.flow, key, Some(path(owner, &self.keys)), parts)?
            .element()
    }
}

impl<R: Send + Sync + 'static, K: Eq, V: PairRow, A, F: crate::flow::FlowAccess, W>
    FieldAccess<R, Pairs<K, V>, A, F, W>
{
    pub fn get(&self, element: impl Borrow<K>) -> Option<V::View<'_>> {
        self.collection()?.get(element.borrow()).map(PairRow::view)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, V::View<'_>)> {
        self.flow
            .flow()
            .set_iter(self.collection().into_iter().flat_map(Pairs::iter))
            .map(|(key, row)| (key, row.view()))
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
