use std::{
    collections::BTreeMap,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use crate::Wake;

pub(super) type Answer = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Durable {
    sequence: u64,
    failed: bool,
    stopping: bool,
    store_id: Option<[u8; 16]>,
    watched: Vec<u64>,
    pending: BTreeMap<u64, Vec<Answer>>,
}

#[derive(Default)]
pub(super) struct Release {
    durable: Mutex<Durable>,
    started: Condvar,
    watchers: Vec<Watch>,
}

struct Watch {
    concepts: &'static [&'static str],
    changed: Condvar,
}

impl Release {
    pub(super) fn new(watches: Vec<&'static [&'static str]>) -> Self {
        Self {
            durable: Mutex::new(Durable {
                watched: vec![0; watches.len()],
                ..Durable::default()
            }),
            started: Condvar::new(),
            watchers: watches
                .into_iter()
                .map(|concepts| Watch {
                    concepts,
                    changed: Condvar::new(),
                })
                .collect(),
        }
    }

    pub(super) fn concepts(&self) -> Vec<&'static str> {
        let mut concepts: Vec<_> = self
            .watchers
            .iter()
            .flat_map(|watch| watch.concepts.iter().copied())
            .collect();
        concepts.sort_unstable();
        concepts.dedup();
        concepts
    }

    fn lock(&self) -> MutexGuard<'_, Durable> {
        self.durable.lock().unwrap_or_else(PoisonError::into_inner)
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

    pub(super) fn advance(&self, sequence: u64, changes: &[(&str, u64)]) {
        let mut durable = self.lock();
        if sequence <= durable.sequence {
            return;
        }
        durable.sequence = sequence;
        if durable.failed {
            return;
        }
        for (watch, latest) in self.watchers.iter().zip(&mut durable.watched) {
            if let Some(changed) = changes
                .iter()
                .filter_map(|&(concept, at)| {
                    (at > *latest && at <= sequence && watch.concepts.contains(&concept))
                        .then_some(at)
                })
                .max()
            {
                *latest = changed;
                watch.changed.notify_all();
            }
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

    pub(super) fn start(&self, store_id: [u8; 16]) {
        self.lock().store_id = Some(store_id);
        self.started.notify_all();
    }

    pub(super) fn store_id(&self) -> Option<[u8; 16]> {
        let state = self
            .started
            .wait_while(self.lock(), |state| {
                !state.stopping && state.store_id.is_none()
            })
            .unwrap_or_else(PoisonError::into_inner);
        if state.stopping { None } else { state.store_id }
    }

    pub(super) fn stopping(&self) -> bool {
        self.lock().stopping
    }

    pub(super) fn stop(&self) {
        self.lock().stopping = true;
        self.wake_all();
    }

    fn wake_all(&self) {
        self.started.notify_all();
        for watch in &self.watchers {
            watch.changed.notify_all();
        }
    }

    pub(super) fn notify(&self, watcher: usize) {
        let _state = self.lock();
        if let Some(watch) = self.watchers.get(watcher) {
            watch.changed.notify_all();
        }
    }

    pub(super) fn wait_past(
        &self,
        watcher: usize,
        sequence: u64,
        deadline: Option<u64>,
        mut now: impl FnMut() -> Option<u64>,
        mut ready: impl FnMut() -> bool,
    ) -> Wake {
        let Some(watch) = self.watchers.get(watcher) else {
            return Wake::Stopping;
        };
        let mut state = self.lock();
        loop {
            if state.stopping {
                return Wake::Stopping;
            }
            let changed = state.watched[watcher];
            if changed > sequence {
                return Wake::Advanced(changed);
            }
            if ready() {
                return Wake::Notified;
            }
            state = if let Some(deadline) = deadline {
                let Some(now) = now() else {
                    return Wake::Stopping;
                };
                if now >= deadline {
                    return Wake::Deadline;
                }
                watch
                    .changed
                    .wait_timeout(state, Duration::from_millis((deadline - now).min(1_000)))
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            } else {
                watch
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner)
            };
        }
    }

    pub(super) fn failed(&self) -> bool {
        self.lock().failed
    }

    pub(super) fn fail(&self) {
        let pending = {
            let mut durable = self.lock();
            durable.failed = true;
            durable.stopping = true;
            self.wake_all();
            std::mem::take(&mut durable.pending)
        };
        drop(pending);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_driver_rechecks_a_clock_that_jumps_forward() {
        use std::{
            sync::{
                atomic::{AtomicU64, Ordering::Relaxed},
                mpsc,
            },
            thread,
        };

        let release = Release::new(vec![&["Timing"]]);
        let clock = AtomicU64::new(0);
        let deadline = 3_600_000;
        let (sampled, first_sample) = mpsc::channel();
        let (woke, result) = mpsc::channel();

        thread::scope(|scope| {
            scope.spawn(|| {
                let mut sampled = Some(sampled);
                let wake = release.wait_past(
                    0,
                    0,
                    Some(deadline),
                    || {
                        let now = clock.load(Relaxed);
                        if let Some(sampled) = sampled.take() {
                            sampled.send(()).unwrap();
                        }
                        Some(now)
                    },
                    || false,
                );
                woke.send(wake).unwrap();
            });
            if let Err(error) = first_sample.recv_timeout(Duration::from_secs(5)) {
                release.stop();
                panic!("clock was never sampled: {error}");
            }
            clock.store(deadline, Relaxed);
            let wake = result.recv_timeout(Duration::from_secs(5));
            release.stop();
            assert_eq!(wake.unwrap(), Wake::Deadline);
        });
    }

    #[test]
    fn each_driver_sees_only_durable_changes_to_its_watched_concepts() {
        let release = Release::new(vec![&["Mailing"], &["Timing"]]);
        let deadline =
            |watcher, sequence| release.wait_past(watcher, sequence, Some(0), || Some(0), || false);
        let changes = [("Mailing", 2), ("Timing", 4)];

        release.advance(1, &changes);
        assert_eq!(deadline(0, 0), Wake::Deadline);
        assert_eq!(deadline(1, 0), Wake::Deadline);
        release.advance(3, &changes);
        assert_eq!(deadline(0, 0), Wake::Advanced(2));
        assert_eq!(deadline(0, 2), Wake::Deadline);
        assert_eq!(deadline(1, 0), Wake::Deadline);
        release.advance(4, &changes);
        assert_eq!(deadline(0, 2), Wake::Deadline);
        assert_eq!(deadline(1, 3), Wake::Advanced(4));
        release.stop();
        assert_eq!(deadline(0, 4), Wake::Stopping);
        assert_eq!(deadline(1, 4), Wake::Stopping);
    }
}
