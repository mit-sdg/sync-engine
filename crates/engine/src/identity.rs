use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Fault, FaultKind, Flow, Store, flow::Slot};

/// An opaque identity. Its internal ordering is not part of SSF state.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ref {
    origin: u64,
    number: u64,
}

pub(crate) fn namespace() -> Result<u64, Fault> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
        next.checked_add(1)
    })
    .map_err(|_| exhausted())
}

fn exhausted() -> Fault {
    Fault::new(FaultKind::IdentityExhausted, "identity origin", vec![])
}

#[derive(Clone, Copy)]
pub struct Origin {
    origin: u64,
    counter: Slot<u64>,
}

impl Origin {
    pub fn new(store: &mut Store) -> Result<Self, Fault> {
        Ok(Self {
            origin: namespace()?,
            counter: store.slot(0),
        })
    }

    pub fn allocate(self, flow: &mut Flow<'_>) -> Ref {
        let Some(counter) = flow.slot_mut(self.counter) else {
            flow.fault(Fault::new(FaultKind::WrongStore, "identity origin", vec![]));
            return Ref::INVALID;
        };
        if let Some(number) = counter.checked_add(1) {
            *counter = number;
            // Unlike rows, issued identities cannot be rolled back: one may have escaped
            // into a fault or an action's caller, and must never name a later member.
            return Ref {
                origin: self.origin,
                number,
            };
        }
        flow.fault(exhausted());
        // No valid origin is zero. The flow cannot publish this identity.
        Ref::INVALID
    }
}

impl Ref {
    const INVALID: Self = Self {
        origin: 0,
        number: 0,
    };
}
