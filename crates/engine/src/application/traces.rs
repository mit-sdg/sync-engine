use std::collections::VecDeque;

use crate::{Fault, FaultReplay, TraceId};

pub(super) const RETAINED_FAULTS: usize = 256;

/// The most recent application faults, indexed by trace ID.
#[derive(Default)]
pub struct Traces {
    faults: VecDeque<Fault>,
    next: u64,
}

impl Traces {
    pub fn record(&mut self, mut fault: Fault, now: u64, seed: u64) -> TraceId {
        let id = TraceId(self.next);
        self.next = self.next.wrapping_add(1);
        fault.replay = Some(Box::new(FaultReplay { id, now, seed }));
        if self.faults.len() == RETAINED_FAULTS {
            self.faults.pop_front();
        }
        self.faults.push_back(fault);
        id
    }

    pub fn get(&self, id: TraceId) -> Option<&Fault> {
        let first = self.next.wrapping_sub(self.faults.len() as u64);
        self.faults
            .get(usize::try_from(id.0.wrapping_sub(first)).ok()?)
    }
}
