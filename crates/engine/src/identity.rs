mod slots;

pub(crate) use slots::IdentitySlots;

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

impl Ref {
    pub(crate) fn unissued(namespace: u32, origin: u32) -> Self {
        Self {
            namespace,
            origin,
            number: 0,
        }
    }

    pub(crate) fn is_unissued(self) -> bool {
        self.number == 0
    }
}

impl fmt::Debug for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ref")
            .field("origin", &self.origin)
            .field("number", &self.number)
            .finish()
    }
}

pub(crate) fn parse_identity(text: &str) -> Option<(&str, u64)> {
    let (name, number) = text.rsplit_once('~')?;
    if number.starts_with('0') || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((name, number.parse().ok()?))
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
    pub(crate) counter: Slot<u64>,
}

impl Origin {
    pub fn new(store: &mut Store) -> Result<Self, Fault> {
        Ok(Self {
            origin: store.next_origin()?,
            counter: store.slot(0),
        })
    }

    pub(crate) fn unissued(self) -> Ref {
        Ref::unissued(self.counter.namespace, self.origin)
    }

    pub(crate) fn covers(self, flow: &Flow, id: Ref) -> bool {
        Ref::unissued(id.namespace, id.origin) == self.unissued()
            && flow
                .slot(self.counter)
                .is_some_and(|last| id.number <= *last)
    }

    pub fn allocate(self, flow: &mut Flow<'static>) -> Result<Ref, Fault> {
        let Some(counter) = flow.slot_mut(self.counter) else {
            let fault = Fault::at(FaultKind::WrongStore, "identity origin");
            flow.fault(fault.clone());
            return Err(fault);
        };
        let Some(number) = counter.checked_add(1) else {
            let fault = exhausted();
            flow.fault(fault.clone());
            return Err(fault);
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
