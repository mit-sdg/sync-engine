use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

pub(super) type Answer = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Durable {
    sequence: u64,
    failed: bool,
    pending: BTreeMap<u64, Vec<Answer>>,
}

#[derive(Default)]
pub(super) struct Release(Mutex<Durable>);

impl Release {
    pub(super) fn new() -> Self {
        Self(Mutex::new(Durable::default()))
    }

    fn lock(&self) -> MutexGuard<'_, Durable> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn register(&self, watermark: u64, answer: Answer) {
        let mut durable = self.lock();
        if durable.failed {
            return;
        }
        if watermark > durable.sequence {
            durable.pending.entry(watermark).or_default().push(answer);
        } else {
            answer();
        }
    }

    pub(super) fn advance(&self, sequence: u64) {
        let mut durable = self.lock();
        if sequence <= durable.sequence {
            return;
        }
        durable.sequence = sequence;
        if durable.failed {
            return;
        }
        while let Some(entry) = durable.pending.first_entry() {
            if *entry.key() > sequence {
                break;
            }
            for answer in entry.remove() {
                answer();
            }
        }
    }

    pub(super) fn durable(&self) -> u64 {
        self.lock().sequence
    }

    pub(super) fn failed(&self) -> bool {
        self.lock().failed
    }

    pub(super) fn fail(&self) {
        let pending = {
            let mut durable = self.lock();
            durable.failed = true;
            std::mem::take(&mut durable.pending)
        };
        drop(pending);
    }
}
