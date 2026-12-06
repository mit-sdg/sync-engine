use std::collections::BTreeMap;

use crate::{Fault, FaultKind, Flow, Ref, Store, flow::Slot};

/// One undo entry per changed row, independent of the number of rows in the set.
pub struct Rows<T>(Slot<BTreeMap<Ref, T>>);
impl<T> Copy for Rows<T> {}
impl<T> Clone for Rows<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Rows<T> {
    pub fn new(store: &mut Store) -> Self {
        Self(store.slot(BTreeMap::new()))
    }

    pub fn get<'a>(self, flow: &'a Flow<'_>, id: Ref) -> Option<&'a T> {
        flow.slot(self.0)?.get(&id)
    }

    pub fn put(self, flow: &mut Flow<'_>, id: Ref, row: Option<T>) {
        let Some(rows) = flow.slot_mut(self.0) else {
            flow.fault(Fault::new(FaultKind::WrongStore, "rows", vec![]));
            return;
        };
        let old = replace(rows, id, row);
        flow.undo(move |store| {
            if let Some(rows) = store.get_mut(self.0) {
                replace(rows, id, old);
            }
        });
    }
}

fn replace<T>(rows: &mut BTreeMap<Ref, T>, id: Ref, row: Option<T>) -> Option<T> {
    match row {
        Some(row) => rows.insert(id, row),
        None => rows.remove(&id),
    }
}

pub struct Cell<T>(Slot<Option<T>>);
impl<T> Copy for Cell<T> {}
impl<T> Clone for Cell<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Cell<T> {
    pub fn new(store: &mut Store) -> Self {
        Self(store.slot(None))
    }

    pub fn get<'a>(self, flow: &'a Flow<'_>) -> Option<&'a T> {
        flow.slot(self.0)?.as_ref()
    }

    pub fn put(self, flow: &mut Flow<'_>, value: Option<T>) {
        let Some(cell) = flow.slot_mut(self.0) else {
            flow.fault(Fault::new(FaultKind::WrongStore, "singleton", vec![]));
            return;
        };
        let old = std::mem::replace(cell, value);
        flow.undo(move |store| {
            if let Some(cell) = store.get_mut(self.0) {
                *cell = old;
            }
        });
    }
}
