use std::{
    fmt,
    sync::atomic::{AtomicU32, Ordering},
};

use crate::{Fault, FaultKind, Flow, Store, flow::Slot};

/// An opaque identity.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ref {
    namespace: u32,
    origin: u32,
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
    Fault::new(FaultKind::IdentityExhausted, "identity origin", vec![])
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

    pub fn allocate(self, flow: &mut Flow) -> Ref {
        let Some(counter) = flow.slot_mut(self.counter) else {
            return Ref::INVALID;
        };
        if let Some(number) = counter.checked_add(1) {
            *counter = number;
            // A rolled-back flow may leak an identity, so never reuse it.
            return Ref {
                namespace: self.counter.namespace,
                origin: self.origin,
                number,
            };
        }
        flow.fault(exhausted());
        Ref::INVALID
    }
}

impl Ref {
    pub(crate) const INVALID: Self = Self {
        namespace: 0,
        origin: 0,
        number: 0,
    };
}
