use std::sync::Arc;

use crate::{Facts, Flow, Key, Relations, RowRef, Store, flow::Slot};

/// A singleton whose row is present at installation and cannot be cleared.
pub struct Required<T> {
    replacement: Slot<Option<T>>,
    initial: Arc<T>,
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

impl<T: Send + Sync + 'static> Required<T> {
    pub fn new(
        store: &mut Store,
        relations: Relations,
        key: Key,
        row: T,
        collect: fn(&T, &mut Facts),
    ) -> Self {
        let initial = Arc::new(row);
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

    pub fn persist(&self, store: &mut Store, name: &str)
    where
        T: crate::wire::Wire + PartialEq,
    {
        use crate::{
            persistence::{Change, Storage},
            wire::BadInput,
        };

        let block = name.to_owned();
        let read = self.clone();
        let write = self.clone();
        store.register_storage(Storage::new(
            name,
            self.replacement.index,
            None,
            move |flow, wire, selection, out| {
                if selection.selected(read.replacement.index) {
                    out.push(Change::Singleton {
                        block: block.clone(),
                        value: Some(crate::wire::encode_stored(read.get(flow), wire)?),
                    });
                }
                Ok(())
            },
            move |flow, wire, change| {
                let Change::Singleton {
                    value: Some(value), ..
                } = change
                else {
                    return Err(BadInput::Expected("a required singleton row"));
                };
                write.tx(flow).set(T::decode(&value, wire)?);
                Ok(())
            },
        ));
    }

    pub fn tx<'a>(&'a self, flow: &'a mut Flow<'static>) -> RequiredTx<'a, T> {
        RequiredAccess { single: self, flow }
    }

    pub fn read<'a>(&'a self, flow: &'a Flow<'a>) -> RequiredRead<'a, T> {
        RequiredAccess { single: self, flow }
    }

    pub(crate) fn get<'a>(&'a self, flow: &'a Flow<'_>) -> &'a T {
        // Until the first replacement, the installed row is the current row.
        flow.slot(self.replacement)
            .and_then(Option::as_ref)
            .unwrap_or(&self.initial)
    }

    fn facts(&self, row: &T) -> Facts {
        let mut facts = Facts::new(RowRef::singleton(self.key), self.replacement.index);
        (self.collect)(row, &mut facts);
        facts
    }
}

pub type RequiredTx<'a, T> = RequiredAccess<'a, T, &'a mut Flow<'static>>;
pub type RequiredRead<'a, T> = RequiredAccess<'a, T, &'a Flow<'a>>;

pub struct RequiredAccess<'a, T, F> {
    single: &'a Required<T>,
    flow: F,
}

impl<T: Send + Sync + 'static, F: crate::flow::FlowAccess> RequiredAccess<'_, T, F> {
    pub fn get(&self) -> &T {
        self.single.get(self.flow.flow())
    }
}

impl<T: Send + Sync + 'static> RequiredTx<'_, T> {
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
                if _assigned {
                    self.flow
                        .assign_row(single.relations, single.key, None, &after);
                }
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

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::{
        SiblingWrites,
        wire::{BadInput, Shape, Value, Wire, WireCx},
    };

    struct Collections(Vec<usize>, Vec<usize>);

    impl Wire for Collections {
        fn shape() -> Shape {
            Shape::Row(vec![
                ("first", Vec::<usize>::shape()),
                ("second", Vec::<usize>::shape()),
            ])
        }

        fn encode(&self, cx: &WireCx) -> Value {
            Value::Object(vec![
                ("first".into(), self.0.encode(cx)),
                ("second".into(), self.1.encode(cx)),
            ])
        }

        fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
            Ok(Self(
                Vec::decode(value.required_field("first")?, cx)?,
                Vec::decode(value.required_field("second")?, cx)?,
            ))
        }
    }

    #[test]
    fn projected_edits_of_disjoint_required_fields_do_not_conflict() {
        let mut store = Store::new().unwrap();
        const KEY: Key = Key::new("Collections");
        let relations = Relations::new(&mut store, &[KEY]);
        let cell = Required::new(
            &mut store,
            relations,
            KEY,
            Collections(vec![], vec![]),
            |_, _| {},
        )
        .observe_wire(&[]);
        store
            .flow(0, 0, |flow| {
                flow.watch_siblings();
                let mut siblings = SiblingWrites::default();
                let first = flow.savepoint();
                cell.tx(flow).update_row(Collections(vec![1], vec![]));
                assert!(flow.check_siblings(&mut siblings, first, "First"));
                let second = flow.savepoint();
                cell.tx(flow).update_row(Collections(vec![1], vec![2]));
                assert!(flow.check_siblings(&mut siblings, second, "Second"));
                assert_eq!(cell.read(flow).get().0, [1]);
                assert_eq!(cell.read(flow).get().1, [2]);
                Ok::<_, ()>(())
            })
            .unwrap();
    }
}
