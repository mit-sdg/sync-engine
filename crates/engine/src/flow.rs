use std::{any::Any, collections::BTreeMap, marker::PhantomData, rc::Rc};

use crate::{
    Fault, FaultKind, Key, Ref, RowRef,
    identity::{exhausted, namespace},
    relations::{Relations, Touched},
};

type Undo = Box<dyn FnOnce(&mut Slots)>;
type Startup = Rc<dyn Fn(&mut Flow)>;

/// The time supplied to a flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(pub u64);

#[derive(Debug, PartialEq, Eq)]
pub enum Failure<E> {
    Refused(E),
    Fault(Fault),
}

pub struct Store {
    slots: Slots,
    startup: Vec<Startup>,
    origins: u32,
    ready: bool,
}

impl Store {
    pub fn new() -> Result<Self, Fault> {
        Ok(Self {
            slots: Slots {
                namespace: namespace()?,
                values: vec![],
            },
            startup: vec![],
            origins: 0,
            ready: false,
        })
    }

    /// Registers a callback for store startup.
    pub fn on_startup(&mut self, start: impl Fn(&mut Flow) + 'static) {
        self.ready = false;
        self.startup.push(Rc::new(start));
    }

    pub fn startup<T, E>(
        &mut self,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        self.run(Mode::Startup, now, seed, action)
    }

    pub fn flow<T, E>(
        &mut self,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        if !self.ready {
            return Err(Failure::Fault(Fault::new(
                FaultKind::StartupRequired,
                "store",
                vec![],
            )));
        }
        self.run(Mode::Action, now, seed, action)
    }

    fn run<T, E>(
        &mut self,
        mode: Mode,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        let slots = Slots {
            namespace: self.slots.namespace,
            values: std::mem::take(&mut self.slots.values),
        };
        let mut running = Running {
            store: self,
            flow: Flow {
                slots,
                undo: vec![],
                touched: BTreeMap::new(),
                fault: None,
                now: Time(now),
                random: seed,
                mode,
            },
        };
        let flow = &mut running.flow;
        if flow.is_startup() {
            for start in running.store.startup.clone() {
                start(flow);
            }
        }
        let result = action(flow);
        if let Some(fault) = flow.fault.take() {
            return Err(Failure::Fault(fault));
        }
        let value = result.map_err(Failure::Refused)?;
        for (relations, touched) in flow.touched.values() {
            relations.check(flow, touched).map_err(Failure::Fault)?;
        }
        flow.undo.clear();
        running.store.ready = true;
        Ok(value)
    }

    pub(crate) fn slot<T: 'static>(&mut self, value: T) -> Slot<T> {
        self.slots.insert(value)
    }

    pub(crate) fn get_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        self.slots.get_mut(slot)
    }

    pub(crate) fn next_origin(&mut self) -> Result<u32, Fault> {
        self.origins = self.origins.checked_add(1).ok_or_else(exhausted)?;
        Ok(self.origins)
    }

    pub(crate) fn require_startup(&mut self) {
        self.ready = false;
    }
}

pub(crate) struct Slots {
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

    pub(crate) fn get_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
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

enum Mode {
    Startup,
    Action,
}

pub struct Flow {
    slots: Slots,
    undo: Vec<Undo>,
    touched: BTreeMap<usize, (Relations, Touched)>,
    fault: Option<Fault>,
    now: Time,
    random: u64,
    mode: Mode,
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

    pub fn is_startup(&self) -> bool {
        matches!(self.mode, Mode::Startup)
    }

    pub fn fault(&mut self, fault: Fault) -> Fault {
        record_fault(&mut self.fault, fault)
    }

    pub fn missing_member(&mut self, key: Key, id: Option<Ref>) {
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

    pub(crate) fn require<T: 'static>(
        &mut self,
        slot: Slot<Option<T>>,
        declaration: &'static str,
    ) -> Result<&T, Fault> {
        self.slots
            .get(slot)
            .and_then(Option::as_ref)
            .ok_or_else(|| {
                record_fault(
                    &mut self.fault,
                    Fault::new(FaultKind::MissingSingleton, declaration, vec![]),
                )
            })
    }

    pub(crate) fn undo(&mut self, undo: impl FnOnce(&mut Slots) + 'static) {
        self.undo.push(Box::new(undo));
    }

    pub(crate) fn touched(&mut self, index: usize, relations: Relations) -> &mut Touched {
        &mut self
            .touched
            .entry(index)
            .or_insert_with(|| (relations, Touched::default()))
            .1
    }
}

fn record_fault(first: &mut Option<Fault>, fault: Fault) -> Fault {
    if first.is_none() {
        *first = Some(fault.clone());
    }
    fault
}

struct Running<'a> {
    store: &'a mut Store,
    flow: Flow,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        while let Some(undo) = self.flow.undo.pop() {
            undo(&mut self.flow.slots);
        }
        std::mem::swap(&mut self.store.slots, &mut self.flow.slots);
    }
}
