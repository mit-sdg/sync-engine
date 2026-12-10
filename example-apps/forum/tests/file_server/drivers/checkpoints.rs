use engine::persistence::JournalMaintenance;

use super::*;

struct FinishingJournal {
    file: Box<dyn Journal>,
    finishing: mpsc::Sender<()>,
}

impl Journal for FinishingJournal {
    fn store_id(&self) -> Result<[u8; 16], JournalError> {
        self.file.store_id()
    }

    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
        self.file.load_state()
    }

    fn migration(
        &mut self,
    ) -> Result<&mut dyn engine::persistence::MigrationJournal, JournalError> {
        self.file.migration()
    }

    fn append(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), JournalError> {
        self.file.append(sequence, schema, commit, checkpoint)
    }

    fn sync(&mut self) -> Result<u64, JournalError> {
        self.file.sync()
    }

    fn maintain(&mut self, now: u64) -> Result<JournalMaintenance, LoadError> {
        self.file.maintain(now)
    }

    fn finish(&mut self) -> Result<JournalMaintenance, LoadError> {
        self.finishing.send(()).unwrap();
        self.file.finish()
    }

    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        self.file.checkpoint(snapshot)
    }
}

#[test]
fn shutdown_propagates_a_build_failure_after_the_writers_last_sync() {
    let scratch = Scratch::new("shutdown-checkpointer");
    let (building, started) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (finishing, closing) = mpsc::channel();
    let file =
        persistence::open_with_snapshots(scratch.data(), OpenMode::CreateIfMissing, 1, move |_| {
            building.send(()).unwrap();
            blocked.recv_timeout(TEST_DEADLINE).unwrap();
            Err(LoadError::Promises(Vec::new()))
        })
        .unwrap();
    let harness = Harness::open(Some(Box::new(FinishingJournal { file, finishing })), NOW);
    started.recv_timeout(TEST_DEADLINE).unwrap();
    thread::scope(|scope| {
        let shutdown = scope.spawn(move || harness.finish());
        closing.recv_timeout(TEST_DEADLINE).unwrap();
        release.send(()).unwrap();
        assert!(matches!(
            shutdown.join().unwrap(),
            Err(ServeError::WriterStopped)
        ));
    });
}

#[test]
fn an_explicit_checkpoint_queues_a_build_and_leaves_the_app_running() {
    let scratch = Scratch::new("explicit-checkpoint");
    let journal = persistence::open_with_snapshots(
        scratch.data(),
        OpenMode::CreateIfMissing,
        u64::MAX,
        forum::rebuild_snapshot,
    )
    .unwrap();
    let harness = Harness::open(Some(journal), NOW);
    harness
        .writer
        .run_shared(|app, _, _| app.checkpoint())
        .unwrap()
        .unwrap();
    assert!(
        harness
            .writer
            .run_shared(|app, _, _| app.stopped().is_none())
            .unwrap()
    );
    harness.finish().unwrap();
    assert!(scratch.data().join("snap-1").is_file());
}
