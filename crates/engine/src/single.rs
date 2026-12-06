use crate::{Facts, Fault, FaultKind, Flow, Key, Relations, Row, RowRef, Store, rows::Cell};

/// Whether a singleton must be present at commit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Required,
    Optional,
}

/// A singleton row.
pub struct Single<T> {
    cell: Cell<T>,
    relations: Relations,
    key: Key,
    count: Count,
}

impl<T> Copy for Single<T> {}
impl<T> Clone for Single<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Row + 'static> Single<T> {
    pub fn new(store: &mut Store, relations: Relations, key: Key, count: Count) -> Self {
        let cell = Self {
            cell: Cell::new(store),
            relations,
            key,
            count,
        };
        if count == Count::Required {
            store.on_startup(move |flow| cell.refresh(flow));
        }
        cell
    }

    pub fn initially(self, store: &mut Store, default: fn() -> T) -> Self {
        store.on_startup(move |flow| {
            let mut single = self.tx(flow);
            if single.optional().is_none() {
                single.set(default());
            }
        });
        self
    }

    pub fn tx(self, flow: &mut Flow) -> SingleTx<'_, T> {
        SingleTx { single: self, flow }
    }

    pub fn get(self, flow: &Flow) -> Option<&T> {
        self.cell.get(flow)
    }

    fn refresh(self, flow: &mut Flow) {
        let root = RowRef::singleton(self.key);
        let mut facts = Facts::new(root.clone());
        if let Some(row) = self.get(flow) {
            row.facts(&mut facts);
        } else if self.count == Count::Required {
            facts.missing(self.key, root);
        }
        self.relations.replace(flow, facts);
    }
}

/// A flow's access to a singleton.
pub struct SingleTx<'a, T> {
    single: Single<T>,
    flow: &'a mut Flow,
}

impl<T: Row + 'static> SingleTx<'_, T> {
    pub fn get(&mut self) -> Result<&T, Fault> {
        self.single
            .cell
            .required(self.flow, self.single.key.declaration())
    }

    pub fn optional(&self) -> Option<&T> {
        self.single.get(self.flow)
    }

    pub fn try_get(&mut self) -> Option<&T> {
        startup_only(self.flow, self.single.key).then_some(())?;
        self.optional()
    }

    pub fn set(&mut self, row: T) {
        self.single.cell.put(self.flow, Some(row));
        self.single.refresh(self.flow);
    }

    pub fn clear(&mut self) {
        self.single.cell.put(self.flow, None);
        self.single.refresh(self.flow);
    }
}

impl<T: Clone + Row + 'static> SingleTx<'_, T> {
    pub fn change<O>(&mut self, edit: impl FnOnce(&mut T) -> Option<O>) -> Option<O> {
        let mut row = self.optional()?.clone();
        let result = edit(&mut row)?;
        self.set(row);
        Some(result)
    }
}

pub(crate) fn startup_only(flow: &mut Flow, key: Key) -> bool {
    if flow.is_startup() {
        true
    } else {
        flow.fault(Fault::new(
            FaultKind::StartupOnly,
            key.declaration(),
            vec![],
        ));
        false
    }
}
