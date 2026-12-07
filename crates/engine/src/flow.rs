use std::{any::Any, collections::BTreeMap, marker::PhantomData};

use crate::{
    Fault, FaultKind, Key, Ref, RowRef,
    identity::{exhausted, namespace},
    relations::{Relations, Touched},
};

type Undo = Box<dyn FnOnce(&mut Slots)>;

/// The time supplied to a flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(pub u64);

#[derive(Debug, PartialEq, Eq)]
pub enum Failure<E> {
    Refused(E),
    Fault(Fault),
}

pub struct Store {
    transaction: Transaction<[(); 0]>,
    installed: BTreeMap<usize, (Relations, Touched)>,
    origins: u32,
}

impl Store {
    pub fn new() -> Result<Self, Fault> {
        Ok(Self {
            transaction: Transaction {
                slots: Slots {
                    namespace: namespace()?,
                    values: vec![],
                },
                undo: vec![],
                touched: BTreeMap::new(),
                fault: None,
                now: Time(0),
                random: 0,
                _tail: [],
            },
            installed: BTreeMap::new(),
            origins: 0,
        })
    }

    /// Runs a flow to seed application state.
    pub fn startup<T, E>(
        &mut self,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        self.flow(now, seed, action)
    }

    pub fn flow<T, E>(
        &mut self,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        self.transaction.touched.clone_from(&self.installed);
        let running = Running(&mut self.transaction);
        let flow = &mut *running.0;
        flow.now = Time(now);
        flow.random = seed;
        let result = action(flow);
        if let Some(fault) = flow.fault.take() {
            return Err(Failure::Fault(fault));
        }
        let value = result.map_err(Failure::Refused)?;
        for (relations, touched) in flow.touched.values() {
            relations.check(flow, touched).map_err(Failure::Fault)?;
        }
        flow.undo.clear();
        self.installed.clear();
        Ok(value)
    }

    pub(crate) fn slot<T: 'static>(&mut self, value: T) -> Slot<T> {
        self.transaction.slots.insert(value)
    }

    pub(crate) fn get_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        self.transaction.slots.get_mut(slot)
    }

    pub(crate) fn next_origin(&mut self) -> Result<u32, Fault> {
        self.origins = self.origins.checked_add(1).ok_or_else(exhausted)?;
        Ok(self.origins)
    }

    pub(crate) fn installed(&mut self, index: usize, relations: Relations) -> &mut Touched {
        touched(&mut self.installed, index, relations)
    }
}

struct Slots {
    namespace: u32,
    values: Vec<Box<dyn Any>>,
}

impl Slots {
    fn insert<T: 'static>(&mut self, value: T) -> Slot<T> {
        let slot = Slot {
            namespace: self.namespace,
            index: self.values.len(),
            ty: PhantomData,
        };
        self.values.push(Box::new(value));
        slot
    }

    fn get<T: 'static>(&self, slot: Slot<T>) -> Option<&T> {
        (slot.namespace == self.namespace).then_some(())?;
        self.values.get(slot.index)?.downcast_ref()
    }

    fn get_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        (slot.namespace == self.namespace).then_some(())?;
        self.values.get_mut(slot.index)?.downcast_mut()
    }
}

pub(crate) struct Slot<T> {
    pub(crate) namespace: u32,
    pub(crate) index: usize,
    ty: PhantomData<fn() -> T>,
}

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Slot<T> {}

/// A store's borrowed transaction. It cannot be moved out of a callback.
///
/// ```compile_fail,E0277
/// # use engine::Store;
/// # fn exchange(a: &mut Store, b: &mut Store) {
/// a.flow(0, 0, |outer| {
///     b.flow(0, 0, |inner| {
///         std::mem::swap(outer, inner);
///         Ok::<_, ()>(())
///     })
/// });
/// # }
/// ```
pub type Flow = Transaction<[()]>;

pub struct Transaction<Tail: ?Sized> {
    slots: Slots,
    undo: Vec<Undo>,
    touched: BTreeMap<usize, (Relations, Touched)>,
    fault: Option<Fault>,
    now: Time,
    random: u64,
    // Callbacks see an unsized view, so they cannot replace the transaction.
    _tail: Tail,
}

impl Flow {
    pub fn now(&self) -> Time {
        self.now
    }

    /// A non-cryptographic SplitMix64 draw.
    pub fn random(&mut self) -> u64 {
        self.random = self.random.wrapping_add(0x9e3779b97f4a7c15);
        let mut n = self.random;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        n ^ (n >> 31)
    }

    pub(crate) fn fault(&mut self, fault: Fault) {
        if self.fault.is_none() {
            self.fault = Some(fault);
        }
    }

    pub(crate) fn missing_member(&mut self, key: Key, id: Option<Ref>) {
        let member = id.map_or_else(|| RowRef::singleton(key), |id| RowRef::row(key, id));
        self.fault(Fault::new(
            FaultKind::MissingMember,
            key.declaration(),
            vec![member],
        ));
    }

    pub(crate) fn slot<T: 'static>(&self, slot: Slot<T>) -> Option<&T> {
        self.slots.get(slot)
    }

    pub(crate) fn slot_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        self.slots.get_mut(slot)
    }

    pub(crate) fn replace<T: 'static, V: 'static>(
        &mut self,
        slot: Slot<T>,
        value: V,
        replace: impl Fn(&mut T, V) -> V + 'static,
    ) {
        let Some(current) = self.slots.get_mut(slot) else {
            return;
        };
        let old = replace(current, value);
        self.undo.push(Box::new(move |slots| {
            if let Some(slot) = slots.get_mut(slot) {
                replace(slot, old);
            }
        }));
    }

    pub(crate) fn touched(&mut self, index: usize, relations: Relations) -> &mut Touched {
        touched(&mut self.touched, index, relations)
    }
}

fn touched(
    relations_touched: &mut BTreeMap<usize, (Relations, Touched)>,
    index: usize,
    relations: Relations,
) -> &mut Touched {
    &mut relations_touched
        .entry(index)
        .or_insert_with(|| (relations, Touched::default()))
        .1
}

struct Running<'a>(&'a mut Flow);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        while let Some(undo) = self.0.undo.pop() {
            undo(&mut self.0.slots);
        }
        self.0.touched.clear();
        self.0.fault = None;
    }
}
