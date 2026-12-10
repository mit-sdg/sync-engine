use std::sync::{Arc, Mutex, PoisonError};

use super::{
    ChangeSet, Journal, JournalError, LoadError, LoadedState, MigrationJournal, Replay,
    SchemaDescription, Snapshot,
};

/// A shareable journal for in-process tests.
pub struct MemoryJournal {
    store_id: [u8; 16],
    durable: Arc<Mutex<Option<Replay>>>,
    pending: Vec<MemoryCommit>,
}

struct MemoryCommit {
    sequence: u64,
    schema: Option<SchemaDescription>,
    commit: ChangeSet,
    checkpoint: Option<Snapshot>,
}

impl Clone for MemoryJournal {
    fn clone(&self) -> Self {
        Self {
            store_id: self.store_id,
            durable: self.durable.clone(),
            pending: Vec::new(),
        }
    }
}

impl MemoryJournal {
    pub fn new() -> Result<Self, getrandom::Error> {
        let mut store_id = [0; 16];
        getrandom::fill(&mut store_id)?;
        Ok(Self {
            store_id,
            durable: Arc::default(),
            pending: Vec::new(),
        })
    }

    pub fn replay(&self) -> Option<Replay> {
        self.durable
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Journal for MemoryJournal {
    fn store_id(&self) -> Result<[u8; 16], JournalError> {
        Ok(self.store_id)
    }

    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
        self.replay().map(Replay::into_loaded).transpose()
    }

    fn migration(&mut self) -> Result<&mut dyn MigrationJournal, JournalError> {
        Ok(self)
    }

    fn append(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), JournalError> {
        let durable = self.durable.lock().unwrap_or_else(PoisonError::into_inner);
        let last = self.pending.last().map_or_else(
            || durable.as_ref().map_or(0, |replay| replay.last_sequence),
            |pending| pending.sequence,
        );
        if last.checked_add(1) != Some(sequence) {
            return Err(JournalError::Unavailable);
        }
        self.pending.push(MemoryCommit {
            sequence,
            schema: (last == 0 || checkpoint.is_some()).then(|| schema.clone()),
            commit: commit.clone(),
            checkpoint: checkpoint.cloned(),
        });
        Ok(())
    }

    fn sync(&mut self) -> Result<u64, JournalError> {
        let mut durable = self.durable.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(first) = self.pending.first()
            && durable
                .as_ref()
                .map_or(0, |replay| replay.last_sequence)
                .checked_add(1)
                != Some(first.sequence)
        {
            return Err(JournalError::Unavailable);
        }
        for pending in self.pending.drain(..) {
            let replay = durable.get_or_insert_with(|| Replay {
                schema: SchemaDescription::default(),
                snapshot: None,
                changes: Vec::new(),
                last_sequence: 0,
                last_trace: pending.commit.trace,
                committed_now: 0,
                source: None,
            });
            if let Some(schema) = pending.schema {
                replay.schema = schema;
            }
            replay.last_sequence = pending.sequence;
            replay.last_trace = pending.commit.trace;
            replay.committed_now = replay.committed_now.max(pending.commit.now);
            if let Some(checkpoint) = pending.checkpoint {
                replay.snapshot = Some(checkpoint);
                replay.changes.clear();
            } else {
                replay.changes.push(pending.commit);
            }
        }
        Ok(durable.as_ref().map_or(0, |replay| replay.last_sequence))
    }

    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        if !self.pending.is_empty() {
            return Err(JournalError::Unavailable);
        }
        let mut durable = self.durable.lock().unwrap_or_else(PoisonError::into_inner);
        let replay = durable.as_mut().ok_or(JournalError::Unavailable)?;
        replay.snapshot = Some(snapshot.clone());
        replay.changes.clear();
        Ok(())
    }
}

impl MigrationJournal for MemoryJournal {
    fn load_for_migration(&mut self) -> Result<Option<LoadedState>, LoadError> {
        self.load_state()
    }

    fn finish_load(&mut self) -> Result<(), JournalError> {
        Ok(())
    }

    fn append_migration(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: &Snapshot,
    ) -> Result<(), JournalError> {
        self.append(sequence, schema, commit, Some(checkpoint))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_a_memory_journal_preserves_its_identity() {
        let mut journal = MemoryJournal::new().unwrap();
        let mut reopened = journal.clone();
        journal.load_state().unwrap();
        reopened.load_state().unwrap();
        assert_eq!(journal.store_id().unwrap(), reopened.store_id().unwrap());
        assert_ne!(
            journal.store_id().unwrap(),
            MemoryJournal::new().unwrap().store_id().unwrap()
        );
    }
}
