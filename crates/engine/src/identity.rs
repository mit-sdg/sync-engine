use std::{
    fmt,
    sync::atomic::{AtomicU32, Ordering},
};

use crate::{Fault, FaultKind, Flow, Store, flow::Slot};

/// An opaque identity.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ref {
    pub(crate) namespace: u32,
    pub(crate) origin: u32,
    pub(crate) number: u64,
}

impl fmt::Debug for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ref")
            .field("origin", &self.origin)
            .field("number", &self.number)
            .finish()
    }
}

pub(crate) fn namespace() -> Result<u32, Fault> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
        next.checked_add(1)
    })
    .map_err(|_| exhausted())
}

pub(crate) fn exhausted() -> Fault {
    Fault::at(FaultKind::IdentityExhausted, "identity origin")
}

#[derive(Clone, Copy)]
pub struct Origin {
    origin: u32,
    counter: Slot<u64>,
}

impl Origin {
    pub fn new(store: &mut Store) -> Result<Self, Fault> {
        Ok(Self {
            origin: store.next_origin()?,
            counter: store.slot(0),
        })
    }

    pub fn allocate(self, flow: &mut Flow) -> Result<Ref, Fault> {
        let Some(counter) = flow.slot_mut(self.counter) else {
            return Err(flow.fault(Fault::at(FaultKind::WrongStore, "identity origin")));
        };
        let Some(number) = counter.checked_add(1) else {
            return Err(flow.fault(exhausted()));
        };
        // A rolled-back flow may leak an identity, so never reuse it.
        *counter = number;
        Ok(Ref {
            namespace: self.counter.namespace,
            origin: self.origin,
            number,
        })
    }
}
