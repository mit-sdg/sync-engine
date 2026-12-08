use std::time::{Duration, Instant};

use engine::{CommitSequences, Fault};

use super::release::Release;
use crate::{ServeError, log::Log};

#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub writes: u64,
    pub age: Duration,
}

pub(super) struct Batch<'a> {
    limits: Limits,
    oldest: Option<Instant>,
    release: &'a Release,
    log: &'a Log,
    writes: u64,
    syncs: u64,
}

impl<'a> Batch<'a> {
    pub(super) fn new(limits: Limits, release: &'a Release, log: &'a Log) -> Self {
        Self {
            limits,
            oldest: None,
            release,
            log,
            writes: 0,
            syncs: 0,
        }
    }

    pub(super) fn check(
        &mut self,
        sequences: CommitSequences,
        writes_waiting: bool,
        sync: impl FnOnce() -> Result<u64, Fault>,
    ) -> Result<(), ServeError> {
        let writes = sequences.committed - sequences.durable;
        if writes == 0 {
            return Ok(());
        }
        let oldest = self.oldest.get_or_insert_with(Instant::now);
        if !writes_waiting || writes >= self.limits.writes || oldest.elapsed() >= self.limits.age {
            let durable = match sync() {
                Ok(durable) if durable == sequences.committed => durable,
                result => {
                    match result {
                        Err(fault) => self.log.write(format_args!("{fault}")),
                        Ok(sequence) => self.log.write(format_args!(
                            "journal synced through {sequence}, expected {}",
                            sequences.committed,
                        )),
                    }
                    self.release.fail();
                    return Err(ServeError::WriterStopped);
                }
            };
            self.release.advance(durable);
            self.oldest = None;
            self.writes += writes;
            self.syncs += 1;
        }
        Ok(())
    }

    pub(super) fn immediate(&mut self, before: u64, durable: u64) {
        self.release.advance(durable);
        self.writes += durable - before;
        self.syncs += durable - before;
    }
}

impl Drop for Batch<'_> {
    fn drop(&mut self) {
        if self.syncs > 0 {
            self.log.write(format_args!(
                "journal writes={} syncs={} writes_per_sync={:.3}",
                self.writes,
                self.syncs,
                self.writes as f64 / self.syncs as f64,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn two_milliseconds_since_the_oldest_commit_forces_sync_with_writes_waiting() {
        let settings = Settings::<()>::default();
        assert_eq!(settings.commit_batch_age, Duration::from_millis(2));
        let release = Release::new();
        let log = Log::start(std::io::sink(), || {}).unwrap();
        let mut batch = Batch::new(
            Limits {
                writes: settings.commit_batch_writes,
                age: settings.commit_batch_age,
            },
            &release,
            &log,
        );
        batch.oldest = Some(Instant::now() - Duration::from_millis(2));
        let mut synced = false;
        batch
            .check(
                CommitSequences {
                    committed: 2,
                    durable: 1,
                },
                true,
                || {
                    synced = true;
                    Ok(2)
                },
            )
            .unwrap();
        assert!(synced);
    }
}
