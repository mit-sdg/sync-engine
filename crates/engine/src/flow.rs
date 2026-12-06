use std::{any::Any, collections::BTreeMap, marker::PhantomData, rc::Rc};

use crate::{
    Fault, FaultKind,
    identity::namespace,
    relations::{Relations, Touched},
};

type Undo = Box<dyn FnOnce(&mut Store)>;
type Startup = Rc<dyn Fn(&mut Flow<'_>)>;

#[derive(Debug, PartialEq, Eq)]
pub enum Failure<E> {
    Refused(E),
    Fault(Fault),
}

pub struct Store {
    namespace: u64,
    slots: Vec<Box<dyn Any>>,
    startup: Vec<Startup>,
    ready: bool,
}

impl Store {
    pub fn new() -> Result<Self, Fault> {
        Ok(Self {
            namespace: namespace()?,
            slots: vec![],
            startup: vec![],
            ready: false,
        })
    }

    /// Registered by generated state at installation, even for concepts no action visits.
    pub fn on_startup(&mut self, start: impl Fn(&mut Flow<'_>) + 'static) {
        self.ready = false;
        self.startup.push(Rc::new(start));
    }

    pub fn startup<T, E>(
        &mut self,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow<'_>) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        self.run(Mode::Startup, now, seed, action)
    }

    pub fn flow<T, E>(
        &mut self,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow<'_>) -> Result<T, E>,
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
        action: impl FnOnce(&mut Flow<'_>) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        let mut flow = Flow {
            store: self,
            undo: vec![],
            touched: BTreeMap::new(),
            fault: None,
            now,
            random: seed,
            mode,
        };
        if flow.is_startup() {
            for start in flow.store.startup.clone() {
                start(&mut flow);
            }
        }
        let result = action(&mut flow);
        if let Some(fault) = flow.fault.take() {
            return Err(Failure::Fault(fault));
        }
        let value = result.map_err(Failure::Refused)?;
        for (relations, touched) in flow.touched.values() {
            relations.check(&flow, touched).map_err(Failure::Fault)?;
        }
        flow.undo.clear();
        flow.store.ready = true;
        Ok(value)
    }

    pub(crate) fn slot<T: 'static>(&mut self, value: T) -> Slot<T> {
        let slot = Slot {
            namespace: self.namespace,
            index: self.slots.len(),
            ty: PhantomData,
        };
        self.slots.push(Box::new(value));
        slot
    }

    pub(crate) fn get<T: 'static>(&self, slot: Slot<T>) -> Option<&T> {
        (slot.namespace == self.namespace).then_some(())?;
        self.slots.get(slot.index)?.downcast_ref()
    }

    pub(crate) fn get_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        (slot.namespace == self.namespace).then_some(())?;
        self.slots.get_mut(slot.index)?.downcast_mut()
    }
}

pub(crate) struct Slot<T> {
    namespace: u64,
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

pub struct Flow<'a> {
    store: &'a mut Store,
    undo: Vec<Undo>,
    touched: BTreeMap<usize, (Relations, Touched)>,
    fault: Option<Fault>,
    now: u64,
    random: u64,
    mode: Mode,
}

impl Flow<'_> {
    pub fn now(&self) -> u64 {
        self.now
    }

    /// SplitMix64: deterministic, for replay, not for secret credentials.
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
        if self.fault.is_none() {
            self.fault = Some(fault.clone());
        }
        fault
    }

    pub(crate) fn slot<T: 'static>(&self, slot: Slot<T>) -> Option<&T> {
        self.store.get(slot)
    }

    pub(crate) fn slot_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        self.store.get_mut(slot)
    }

    pub(crate) fn undo(&mut self, undo: impl FnOnce(&mut Store) + 'static) {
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

impl Drop for Flow<'_> {
    fn drop(&mut self) {
        while let Some(undo) = self.undo.pop() {
            undo(self.store);
        }
    }
}
