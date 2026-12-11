use super::*;
use engine::{
    Fault, Served, TraceId,
    persistence::{
        Change, ChangeSet, Journal, JournalError, LoadError, LoadedState, MigrationJournal,
        SchemaDescription, Snapshot,
    },
    wire::Value as StoredValue,
};
use tasks::generated::App;

const OLD_LOG: &[u8] = include_bytes!("../fixtures/v1-store/log-1");

#[test]
fn migrates_the_old_journal_and_keeps_task_rows_reminders_and_counters() {
    let scratch = Scratch::new("task-migration");
    seed(&scratch);
    let before = persistence::read_state(scratch.data()).unwrap();

    let verification = Command::new(env!("CARGO_BIN_EXE_tasks-serve"))
        .args(["verify", "--migrate"])
        .arg(scratch.data())
        .output()
        .unwrap();
    assert!(verification.status.success(), "{verification:?}");
    let report = String::from_utf8(verification.stdout).unwrap();
    for section in ["Before", "After"] {
        assert!(report.contains(section));
    }
    assert_eq!(report.matches("Tasking.Tasks: 2").count(), 2);
    assert_eq!(report.matches("  stage.Open: 2").count(), 2);
    assert_eq!(fs::read_dir(scratch.data()).unwrap().count(), 1);
    assert_eq!(fs::read(scratch.data().join("log-1")).unwrap(), OLD_LOG);
    assert_eq!(
        persistence::read_state(scratch.data())
            .unwrap()
            .last_sequence,
        before.last_sequence
    );

    let open = || {
        tasks::start_with_journal(
            before.committed_now,
            0,
            |_| Err(engine::EntropyUnavailable),
            Some(persistence::open(scratch.data(), OpenMode::Existing).unwrap()),
        )
        .unwrap()
    };
    drop(open());
    let after = persistence::read_state(scratch.data()).unwrap();
    assert_eq!(after.state.schema, App::schema_description());
    assert_eq!(after.last_sequence, before.last_sequence + 1);
    for block in ["Tasking.Tasks", "Timing.Jobs", "Authenticating.Users"] {
        let old = &before.state.blocks[block];
        let new = &after.state.blocks[block];
        assert_eq!(old.rows, new.rows, "{block}");
        assert_eq!(old.counter, new.counter, "{block}");
    }

    let mut app = open();
    use engine::{Reply, wire::Value as Wire};
    let list = |app: &mut App| {
        let Some(Reply::Answered(answer)) = app.dispatch(
            "/tasks/list",
            before.committed_now,
            0,
            &Wire::Object(vec![]),
        ) else {
            panic!("expected tasks");
        };
        serde_json::from_slice::<Value>(&engine::wire::json::encode(&answer).unwrap()).unwrap()
    };
    assert_eq!(
        list(&mut app),
        json!({"tasks": [
            {"task":"Tasking.Tasks~1", "stage":"Open"},
            {"task":"Tasking.Tasks~2", "stage":"Open"}
        ]})
    );
    assert_eq!(app.sequences().durable, after.last_sequence);
    let third = app
        .without_reactions(before.committed_now, 0, |direct| {
            direct.tasking.add(
                tasks::tasking::values::Title("Third".into()),
                engine::Time(1000),
            )
        })
        .unwrap();
    assert_eq!(
        app.wire().encode_identity(third.into()),
        Wire::String("Tasking.Tasks~3".into())
    );
    drop(app);
    let mut app = open();
    assert_eq!(list(&mut app)["tasks"][2]["task"], "Tasking.Tasks~3");
}

fn seed(scratch: &Scratch) {
    fs::DirBuilder::new()
        .mode(0o700)
        .create(scratch.data())
        .unwrap();
    fs::write(scratch.data().join("log-1"), OLD_LOG).unwrap();
}

fn open(scratch: &Scratch) -> Box<dyn Journal> {
    persistence::open(scratch.data(), OpenMode::Existing).unwrap()
}

fn state(scratch: &Scratch) -> LoadedState {
    persistence::read_state(scratch.data()).unwrap()
}

fn start(journal: Box<dyn Journal>) -> Result<App, Fault> {
    tasks::start_with_journal(10, 0, |_| Err(engine::EntropyUnavailable), Some(journal))
}
struct Pause {
    journal: Box<dyn Journal>,
    directory: PathBuf,
    at: String,
}

impl Pause {
    fn pause(&self, point: &str) {
        if self.at == point {
            fs::write(self.directory.join("paused"), point).unwrap();
            loop {
                thread::park();
            }
        }
    }
}

impl Journal for Pause {
    fn store_id(&self) -> Result<[u8; 16], JournalError> {
        self.journal.store_id()
    }
    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
        self.journal.load_state()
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
        self.journal.append(sequence, schema, commit, checkpoint)
    }
    fn sync(&mut self) -> Result<u64, JournalError> {
        self.pause("before-publish");
        let sequence = self.journal.sync()?;
        self.pause("after-publish");
        Ok(sequence)
    }
    fn checkpoint(&mut self, snap: &Snapshot) -> Result<(), JournalError> {
        self.journal.checkpoint(snap)
    }
}

impl MigrationJournal for Pause {
    fn load_for_migration(&mut self) -> Result<Option<LoadedState>, LoadError> {
        self.journal
            .migration()
            .map_err(LoadError::Journal)?
            .load_for_migration()
    }
    fn finish_load(&mut self) -> Result<(), JournalError> {
        self.journal.migration()?.finish_load()
    }
    fn append_migration(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: &Snapshot,
    ) -> Result<(), JournalError> {
        assert_eq!(commit.request, "migration");
        assert!(commit.changes.is_empty());
        self.pause("before-write");
        self.journal
            .migration()?
            .append_migration(sequence, schema, commit, checkpoint)
    }
}

#[test]
fn migration_child() {
    let Ok(at) = std::env::var("TASKS_TEST_MIGRATION_PAUSE") else {
        return;
    };
    let directory = PathBuf::from(std::env::var_os("TASKS_TEST_MIGRATION_DIRECTORY").unwrap());
    let journal = persistence::open(&directory, OpenMode::Existing).unwrap();
    assert!(
        start(Box::new(Pause {
            journal,
            directory,
            at
        }))
        .is_ok()
    );
}

#[test]
fn migration_survives_kills_around_checkpoint_publication() {
    for point in ["before-write", "before-publish", "after-publish"] {
        let scratch = Scratch::new(point);
        seed(&scratch);
        let old_sequence = state(&scratch).last_sequence;
        let mut server = Server {
            child: Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "migrations::migration_child", "--nocapture"])
                .env("TASKS_TEST_MIGRATION_PAUSE", point)
                .env("TASKS_TEST_MIGRATION_DIRECTORY", scratch.data())
                .spawn()
                .unwrap(),
        };
        let deadline = Instant::now() + TEST_DEADLINE;
        while !scratch.data().join("paused").exists() {
            assert!(
                Instant::now() < deadline && server.child.try_wait().unwrap().is_none(),
                "{point}"
            );
            thread::sleep(Duration::from_millis(10));
        }
        server.kill();
        let published = point == "after-publish";
        assert_eq!(
            state(&scratch).last_sequence,
            old_sequence + u64::from(published)
        );
        for _ in 0..2 {
            drop(start(open(&scratch)).unwrap());
            let done = state(&scratch);
            assert_eq!(done.state.schema, App::schema_description());
            assert_eq!(done.state.blocks["Tasking.Tasks"].rows.len(), 2);
            assert_eq!(done.last_sequence, old_sequence + 1);
        }
    }
}

#[test]
fn pending_after_with_incompatible_payload_refuses_migration() {
    use engine::persistence::{AfterPayload, OrderEdit};
    use engine::wire::object;

    let scratch = Scratch::new("migration-after");
    seed(&scratch);
    let LoadedState {
        state,
        last_sequence,
        last_trace,
        ..
    } = state(&scratch);
    let mut schema = state.schema;
    schema.after_payloads.push(AfterPayload {
        reaction: "old-reaction".into(),
        version: 1,
        fields: vec![],
    });
    let mut checkpoint = Snapshot::default();
    for (block, state) in state.blocks {
        if let Some(last) = state.counter {
            checkpoint.state.push(Change::Counter {
                block: block.clone(),
                last,
            });
        }
        for (id, value) in state.rows {
            checkpoint.state.push(Change::Row {
                block: block.clone(),
                id,
                value: Some(value),
            });
        }
        if let Some(value) = state.singleton {
            checkpoint.state.push(Change::Singleton {
                block: block.clone(),
                value,
            });
        }
        if let Some(members) = state.order {
            checkpoint.state.push(Change::Order { block, members });
        }
    }
    let mut journal = open(&scratch);
    journal.load_state().unwrap();
    let trace = TraceId(last_trace.0 + 1);
    journal
        .append(
            last_sequence + 1,
            &schema,
            &ChangeSet {
                request: "old-release".into(),
                now: 4,
                trace,
                changes: Vec::new(),
            },
            Some(&checkpoint),
        )
        .unwrap();
    journal.sync().unwrap();
    let block = "$after.pending";
    let id = "$after.pending~1";
    journal
        .append(
            last_sequence + 2,
            &schema,
            &ChangeSet {
                request: "old-reaction".into(),
                now: 5,
                trace: TraceId(trace.0 + 1),
                changes: vec![
                    Change::Counter {
                        block: block.into(),
                        last: 1,
                    },
                    Change::Row {
                        block: block.into(),
                        id: id.into(),
                        value: Some(object(vec![
                            ("reaction", StoredValue::String("old-reaction".into())),
                            ("version", StoredValue::Integer(1)),
                            ("payload", StoredValue::Object(vec![])),
                        ])),
                    },
                    Change::OrderEdits {
                        block: block.into(),
                        edits: vec![OrderEdit::Append { id: id.into() }],
                    },
                ],
            },
            None,
        )
        .unwrap();
    journal.sync().unwrap();
    drop(journal);
    let error = start(open(&scratch)).err().unwrap().to_string();
    assert!(
        error.contains("Pending reaction old-reaction was removed"),
        "{error}"
    );
    assert_eq!(self::state(&scratch).last_sequence, last_sequence + 2);
}
