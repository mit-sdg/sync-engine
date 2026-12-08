use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

pub(super) type Answer = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Durable {
    sequence: u64,
    pending: BTreeMap<u64, Vec<Answer>>,
}

/// A missing durable state means the writer has permanently failed.
pub(super) struct Release(Mutex<Option<Durable>>);

impl Release {
    pub(super) fn new() -> Self {
        Self(Mutex::new(Some(Durable::default())))
    }

    fn lock(&self) -> MutexGuard<'_, Option<Durable>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn register(&self, watermark: u64, answer: Answer) {
        let mut state = self.lock();
        let Some(durable) = state.as_mut() else {
            return;
        };
        if watermark > durable.sequence {
            durable.pending.entry(watermark).or_default().push(answer);
        } else {
            answer();
        }
    }

    pub(super) fn advance(&self, sequence: u64) {
        let mut state = self.lock();
        let Some(durable) = state.as_mut() else {
            return;
        };
        if sequence <= durable.sequence {
            return;
        }
        durable.sequence = sequence;
        while let Some(entry) = durable.pending.first_entry() {
            if *entry.key() > sequence {
                break;
            }
            for answer in entry.remove() {
                answer();
            }
        }
    }

    pub(super) fn failed(&self) -> bool {
        self.lock().is_none()
    }

    pub(super) fn fail(&self) {
        let pending = self.lock().take();
        drop(pending);
    }
}
