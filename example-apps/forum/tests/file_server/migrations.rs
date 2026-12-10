use engine::{
    Fault, Served, TraceId,
    persistence::{
        Change, ChangeSet, Journal, JournalError, LoadError, LoadedState, MigrationJournal,
        SchemaDescription, Snapshot,
    },
    wire::{Value as StoredValue, Wire},
};
use forum::{
    Computing,
    generated::{App, NotifyingNotificationId},
    mailing::values::{Html, Recipient, Subject},
};

use super::*;

const MAIL: &str = "Mailing.Messages";
const OLD_LOG: &[u8] = include_bytes!("../fixtures/pre-drivers-store/log-1");

fn seed(scratch: &Scratch) {
    fs::create_dir(scratch.data()).unwrap();
    fs::write(scratch.data().join("log-1"), OLD_LOG).unwrap();
}

fn start(journal: Box<dyn Journal>) -> Result<App, Fault> {
    forum::start_with_journal(
        Computing::new("https://commons.example".into(), None),
        3,
        0,
        |_| Err(engine::EntropyUnavailable),
        Some(journal),
    )
}

fn open(scratch: &Scratch) -> Box<dyn Journal> {
    persistence::open(scratch.data(), OpenMode::Existing).unwrap()
}

fn state(scratch: &Scratch) -> LoadedState {
    persistence::read_state(scratch.data()).unwrap()
}

fn check_migrated(loaded: &LoadedState) {
    assert_eq!(loaded.state.schema, App::schema_description());
    let block = &loaded.state.blocks[MAIL];
    assert_eq!(block.counter, Some(3));
    assert_eq!(
        block.rows.keys().map(String::as_str).collect::<Vec<_>>(),
        ["Mailing.Messages~1", "Mailing.Messages~2",]
    );
    for (index, (id, row)) in block.rows.iter().enumerate() {
        assert_eq!(
            row.required_field("generation"),
            Ok(&StoredValue::Integer(1)),
            "{id}"
        );
        assert_eq!(
            row.required_field("attempts"),
            Ok(&StoredValue::Integer(0)),
            "{id}"
        );
        let stage = row.required_field("stage").unwrap();
        let kind = ["Queued", "Sent"][index];
        assert_eq!(
            stage.required_field("kind"),
            Ok(&StoredValue::String(kind.into()))
        );
        let fields = stage.required_field("fields").unwrap();
        if index == 1 {
            assert_eq!(
                fields.required_field("sentAt"),
                Ok(&StoredValue::Integer(0))
            );
        }
    }
}

#[test]
fn migrates_the_pre_driver_forum_and_keeps_the_allocator_high_water_mark() {
    let scratch = Scratch::new("migrate");
    seed(&scratch);
    let before = state(&scratch);
    let app = start(open(&scratch)).unwrap();
    drop(app);
    let done = state(&scratch);
    check_migrated(&done);
    let account_id = "Authenticating.Users~1";
    let old = &before.state.blocks["Authenticating.Users"].rows[account_id];
    let account = &done.state.blocks["Authenticating.Users"].rows[account_id];
    let profile = &done.state.blocks["Profiling.Users"].rows[account_id];
    assert_eq!(account.field("email"), Ok(None));
    assert_eq!(
        account.required_field("passwordVerifier"),
        old.required_field("passwordVerifier")
    );
    assert_eq!(profile.required_field("email"), old.required_field("email"));
    assert_eq!(
        profile.required_field("displayName"),
        old.required_field("username")
    );

    assert_eq!(done.last_sequence, before.last_sequence + 1);
    assert_eq!(done.committed_now, before.committed_now);
    assert_eq!(fs::read(scratch.data().join("log-1")).unwrap(), OLD_LOG);
    let backup = scratch
        .data()
        .join(format!("before-migration-{}", before.last_sequence));
    let archived = persistence::read_state(backup).unwrap();
    assert_eq!(archived.state, before.state);
    assert_eq!(archived.last_sequence, before.last_sequence);

    let mut app = start(open(&scratch)).unwrap();
    let key = NotifyingNotificationId::decode(
        &StoredValue::String("Notifying.Notifications~4".into()),
        app.wire(),
    )
    .unwrap();
    let new = app
        .without_reactions(4, 0, |direct| {
            direct.mailing.enqueue(
                key,
                Recipient("mara@example.test".into()),
                Subject("Next".into()),
                "next".into(),
                Html("<p>next</p>".into()),
            )
        })
        .unwrap();
    assert_eq!(
        new.encode(app.wire()),
        StoredValue::String("Mailing.Messages~4".into())
    );
    drop(app);
    assert_eq!(state(&scratch).last_sequence, done.last_sequence + 1);
}

#[test]
fn forum_order_migration_preserves_rows_and_counters_and_orders_each_seq_once() {
    use forum::{generated::AuthenticatingUserId, posting::values::Content};

    let scratch = Scratch::new("forum-order");
    fs::create_dir(scratch.data()).unwrap();
    fs::write(
        scratch.data().join("log-1"),
        include_bytes!("../fixtures/pre-forum-order-store/log-1"),
    )
    .unwrap();
    let before = state(&scratch);
    drop(start(open(&scratch)).unwrap());
    let after = state(&scratch);
    assert_eq!(after.state.schema, App::schema_description());
    assert_eq!(after.last_sequence, before.last_sequence + 1);
    for block in [
        "Posting.Posts",
        "Reacting.Reactions",
        "Subscribing.Subscriptions",
        "Notifying.Notifications",
        "Tracking.Registrations",
        "Mailing.Messages",
        "Timing.Jobs",
    ] {
        let old = &before.state.blocks[block];
        let new = &after.state.blocks[block];
        assert_eq!(new.rows, old.rows, "{block}");
        assert_eq!(new.counter, old.counter, "{block}");
        assert_eq!(old.order, None, "{block}");
        let expected: Vec<_> = (1..=12).map(|id| format!("{block}~{id}")).collect();
        assert_eq!(new.order.as_ref(), Some(&expected), "{block}");
    }

    let mut app = start(open(&scratch)).unwrap();
    assert_eq!(app.sequences().durable, after.last_sequence);
    let user = AuthenticatingUserId::decode(
        &StoredValue::String("Authenticating.Users~1".into()),
        app.wire(),
    )
    .unwrap();
    let post = app
        .without_reactions(4, 0, |direct| {
            direct.posting.create(user, Content("Next".into()))
        })
        .unwrap();
    assert_eq!(
        post.encode(app.wire()),
        StoredValue::String("Posting.Posts~16".into())
    );
    drop(app);

    let done = state(&scratch);
    let mut order = after.state.blocks["Posting.Posts"].order.clone().unwrap();
    order.push("Posting.Posts~16".into());
    assert_eq!(done.state.blocks["Posting.Posts"].order, Some(order));
}

#[test]
fn verify_migrate_counts_rows_and_stages_without_writing() {
    let scratch = Scratch::new("verify-migrate");
    seed(&scratch);
    let result = Command::new(env!("CARGO_BIN_EXE_serve"))
        .args(["verify", "--migrate"])
        .arg(scratch.data())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = String::from_utf8(result.stdout).unwrap();
    assert_eq!(text.matches("Mailing.Messages: 2").count(), 2);
    for line in [
        "stage.Queued: 1",
        "stage.Sent: 1",
        "stage.Attempting: 0",
        "stage.Failed: 0",
    ] {
        assert!(text.contains(line), "{text}");
    }
    assert_eq!(fs::read_dir(scratch.data()).unwrap().count(), 1);
    assert_eq!(fs::read(scratch.data().join("log-1")).unwrap(), OLD_LOG);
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
    let Ok(at) = std::env::var("FORUM_TEST_MIGRATION_PAUSE") else {
        return;
    };
    let directory = PathBuf::from(std::env::var_os("FORUM_TEST_MIGRATION_DIRECTORY").unwrap());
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
                .env("FORUM_TEST_MIGRATION_PAUSE", point)
                .env("FORUM_TEST_MIGRATION_DIRECTORY", scratch.data())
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
            check_migrated(&done);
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
