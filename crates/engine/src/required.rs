use std::{ops::Deref, rc::Rc};

use crate::{Facts, Flow, Key, Relations, RowRef, Store, flow::Slot};

/// A singleton whose row is present at installation and cannot be cleared.
pub struct Required<T> {
    replacement: Slot<Option<T>>,
    initial: Rc<T>,
    pub(crate) relations: Relations,
    pub(crate) key: Key,
    collect: fn(&T, &mut Facts),
    #[cfg(debug_assertions)]
    observe: Option<crate::siblings::Observe<T>>,
}

impl<T> Clone for Required<T> {
    fn clone(&self) -> Self {
        Self {
            initial: self.initial.clone(),
            ..*self
        }
    }
}

impl<T: 'static> Required<T> {
    pub fn new(
        store: &mut Store,
        relations: Relations,
        key: Key,
        row: T,
        collect: fn(&T, &mut Facts),
    ) -> Self {
        let initial = Rc::new(row);
        let single = Self {
            replacement: store.slot(None),
            initial,
            relations,
            key,
            collect,
            #[cfg(debug_assertions)]
            observe: None,
        };
        relations.install(store, single.facts(&single.initial));
        single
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

    pub fn tx<'a>(&'a self, flow: &'a mut Flow) -> RequiredTx<'a, T> {
        RequiredAccess { single: self, flow }
    }

    pub fn read<'a>(&'a self, flow: &'a Flow) -> RequiredRead<'a, T> {
        RequiredAccess { single: self, flow }
    }

    pub(crate) fn get<'a>(&'a self, flow: &'a Flow) -> &'a T {
        // Until the first replacement, the installed row is the current row.
        flow.slot(self.replacement)
            .and_then(Option::as_ref)
            .unwrap_or(&self.initial)
    }

    fn facts(&self, row: &T) -> Facts {
        let mut facts = Facts::new(RowRef::singleton(self.key));
        (self.collect)(row, &mut facts);
        facts
    }
}

pub type RequiredTx<'a, T> = RequiredAccess<'a, T, &'a mut Flow>;
pub type RequiredRead<'a, T> = RequiredAccess<'a, T, &'a Flow>;

pub struct RequiredAccess<'a, T, F> {
    single: &'a Required<T>,
    flow: F,
}

impl<T: 'static, F: Deref<Target = Flow>> RequiredAccess<'_, T, F> {
    pub fn get(&self) -> &T {
        self.single.get(&self.flow)
    }
}

impl<T: 'static> RequiredTx<'_, T> {
    pub fn set(&mut self, row: T) {
        self.write(row, true);
    }

    pub(crate) fn update_row(&mut self, row: T) {
        self.write(row, false);
    }

    fn write(&mut self, row: T, _assigned: bool) {
        let single = self.single;
        if single
            .relations
            .check_store(self.flow, single.key.declaration())
            .is_ok()
        {
            let facts = single.facts(&row);
            #[cfg(debug_assertions)]
            if self.flow.watch_writes
                && let Some(observe) = single.observe
            {
                let before = crate::siblings::Observe::row(Some(observe), single.get(self.flow));
                let after = crate::siblings::Observe::row(Some(observe), &row);
                self.flow
                    .assign_row(single.relations, single.key, None, &after);
                self.flow.row_writes(
                    single.relations,
                    single.key,
                    None,
                    Some(before),
                    Some(after),
                );
            }
            self.flow.replace(
                single.replacement,
                single.relations,
                Some(row),
                std::mem::replace,
            );
            single.relations.replace(self.flow, facts);
        }
    }
}
