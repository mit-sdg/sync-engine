use std::{
    collections::VecDeque,
    sync::{Mutex, PoisonError},
};

use crate::{Fault, FaultReplay, TraceId};

pub(super) const RETAINED_FAULTS: usize = 256;

/// The most recent application faults, indexed by trace ID.
#[derive(Default)]
pub struct Traces(Mutex<Records>);

#[derive(Default)]
struct Records {
    faults: VecDeque<Fault>,
    next: u64,
}

impl Traces {
    pub fn record(&self, mut fault: Fault, now: u64, seed: u64) -> TraceId {
        let mut records = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let id = TraceId(records.next);
        records.next = records.next.wrapping_add(1);
        fault.record_replay(FaultReplay { id, now, seed });
        if records.faults.len() == RETAINED_FAULTS {
            records.faults.pop_front();
        }
        records.faults.push_back(fault);
        id
    }

    pub fn get(&self, id: TraceId) -> Option<Fault> {
        let records = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let first = records.next.wrapping_sub(records.faults.len() as u64);
        records
            .faults
            .get(usize::try_from(id.0.wrapping_sub(first)).ok()?)
            .cloned()
    }
}
