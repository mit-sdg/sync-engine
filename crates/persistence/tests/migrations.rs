use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

use engine::{
    Key, Relations, Store, Table, TableOrder, TableSource, TraceId,
    persistence::{
        Atom, Block, BlockKind, Change, ChangeSet, Collection, Field, Journal, JournalError,
        LoadError, LoadedState, Row, SchemaDescription, Snapshot,
        migration::{Migration, Migrations, Result, SchemaVersion, Step},
    },
    wire::{BadInput, Shape, Value, Wire, WireCx, object, stored_field},
};
use persistence::{OpenMode, open, read_state};

#[path = "../../engine/tests/support/replay_oracle.rs"]
mod replay_oracle;
use replay_oracle::{Boundary, assert_matches, stored_snapshot};

const ITEMS: &str = "Example.Items";
const STEPS: &[Step] = &[
    Step {
        from: "0001",
        to: "0002",
        run: change_count,
    },
    Step {
        from: "0002",
        to: "0003",
        run: label_time,
    },
];

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "migration-{label}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn schema(field: &str, ty: &str) -> SchemaDescription {
    SchemaDescription {
        blocks: vec![Block {
            name: ITEMS.into(),
            kind: BlockKind::Owned(Collection::Set),
            row: Row {
                fields: vec![Field {
                    name: field.into(),
                    atom: Atom::Value(format!("Example.{ty}")),
                    optional: false,
                    collection: None,
                    pair: None,
                    stages: vec![],
                }],
                unique: vec![],
            },
        }],
        ..Default::default()
    }
}

fn history(schemas: &[SchemaDescription; 3]) -> [Vec<u8>; 3] {
    schemas.each_ref().map(|schema| schema.to_json().unwrap())
}

fn versions(json: &[Vec<u8>; 3]) -> [SchemaVersion<'_>; 3] {
    ["0001", "0002", "0003"].map(|version| SchemaVersion {
        version,
        json: &json[version.parse::<usize>().unwrap() - 1],
    })
}

fn schemas() -> [SchemaDescription; 3] {
    [
        schema("count", "Count"),
        schema("time", "Time"),
        schema("label", "Label"),
    ]
}

fn change_count(m: &mut Migration<'_>) -> Result<()> {
    assert_eq!(m.now(), 10);
    m.rows(ITEMS, |old, new| new.set("time", old.get("count").unwrap()))
}

fn label_time(m: &mut Migration<'_>) -> Result<()> {
    assert_eq!(m.now(), 10);
    m.rows(ITEMS, |old, new| {
        let value = old.get("time").unwrap();
        let Value::Integer(time) = *value else {
            panic!("expected time");
        };
        old.drop("time")?;
        new.set("label", time.to_string())
    })
}

#[derive(PartialEq)]
struct Item(String);

impl Wire for Item {
    fn shape() -> Shape {
        Shape::Row(vec![("label", Shape::Text)])
    }

    fn encode(&self, _: &WireCx) -> Value {
        object(vec![("label", Value::String(self.0.clone()))])
    }

    fn decode(value: &Value, cx: &WireCx) -> std::result::Result<Self, BadInput> {
        stored_field(
            value
                .required_field("label")
                .and_then(|value| String::decode(value, cx)),
            cx,
            "label",
        )
        .map(Self)
    }
}

fn install() -> (Store, WireCx) {
    let mut store = Store::new().unwrap();
    const KEY: Key = Key::new(ITEMS);
    let relations = Relations::new(&mut store, &[KEY]);
    let table = Table::<Item>::new(
        &mut store,
        relations,
        KEY,
        TableOrder::Set,
        TableSource::Owned,
        |_, _, _, _| {},
    )
    .unwrap();
    table.persist(&mut store, ITEMS);
    let mut wire = WireCx::default();
    wire.register_origin(ITEMS, table.origin().unwrap())
        .unwrap();
    (store, wire)
}

fn seed(directory: &Path, schema: &SchemaDescription, rows: u64) {
    seed_rows(directory, schema, rows, |i| {
        object(vec![("count", Value::Integer(i128::from(i)))])
    });
}

fn seed_rows(directory: &Path, schema: &SchemaDescription, rows: u64, row: impl Fn(u64) -> Value) {
    let mut journal = open(directory, OpenMode::CreateIfMissing).unwrap();
    journal.load_state().unwrap();
    let mut changes = Vec::with_capacity(rows as usize + 1);
    changes.push(Change::Counter {
        block: ITEMS.into(),
        last: rows + 1,
    });
    for i in 1..=rows {
        changes.push(Change::Row {
            block: ITEMS.into(),
            id: format!("{ITEMS}~{i}"),
            value: Some(row(i)),
        });
    }
    journal
        .append(
            1,
            schema,
            &ChangeSet {
                request: "seed".into(),
                now: 10,
                trace: TraceId(0),
                changes,
            },
            None,
        )
        .unwrap();
    journal.sync().unwrap();
}

fn migrate(
    directory: &Path,
    schema: &SchemaDescription,
    migrations: &Migrations<'_>,
) -> std::result::Result<Store, LoadError> {
    let (store, wire) = install();
    store.open_journal_with_migrations(
        open(directory, OpenMode::Existing).unwrap(),
        &wire,
        schema.clone(),
        &[],
        Some(migrations),
    )
}

fn run_chain(rows: u64) {
    let scratch = Scratch::new("chain");
    let schemas = schemas();
    let json = history(&schemas);
    let migrations = Migrations::new(&versions(&json), STEPS, &schemas[2]).unwrap();
    seed(&scratch.0, &schemas[0], rows);

    let start = Instant::now();
    let store = migrate(&scratch.0, &schemas[2], &migrations).unwrap();
    let elapsed = start.elapsed();
    let live = store.snapshot(&WireCx::default()).unwrap();
    let boundary = Boundary {
        store: store.store_id().unwrap(),
        sequence: store.sequences().durable,
        trace: TraceId(1),
        now: store.committed_now(),
        schema: schemas[2].clone(),
    };
    drop(store);
    let mut fresh = open(&scratch.0, OpenMode::Existing).unwrap();
    let loaded = fresh.load_state().unwrap().unwrap();
    assert_eq!(
        boundary,
        Boundary::loaded(fresh.store_id().unwrap(), &loaded)
    );
    assert_matches(
        &boundary,
        &live,
        &stored_snapshot(&loaded),
        "migration checkpoint",
    );
    let block = &loaded.state.blocks[ITEMS];
    assert_eq!(loaded.last_sequence, 2);
    assert_eq!(loaded.last_trace, TraceId(1));
    assert_eq!(loaded.committed_now, 10);
    assert_eq!(block.counter, Some(rows + 1));
    assert_eq!(block.rows.len(), rows as usize);
    assert_eq!(
        block.rows[&format!("{ITEMS}~{rows}")].required_field("label"),
        Ok(&Value::String(rows.to_string()))
    );
    assert_eq!(loaded.state.schema, schemas[2]);
    if rows == 1_000_000 {
        let old_bytes = fs::metadata(scratch.0.join("log-1")).unwrap().len();
        let new_bytes = fs::metadata(scratch.0.join("log-2")).unwrap().len();
        eprintln!(
            "{rows} live rows, two steps, replay through durable publication: {elapsed:?} ({old_bytes} old log bytes, {new_bytes} checkpoint segment bytes)"
        );
    }
}

#[test]
fn skips_an_intermediate_release_and_publishes_one_checkpoint() {
    run_chain(3);
}

#[test]
#[ignore = "writes and migrates one million live rows; run in release mode"]
fn migrate_million_rows() {
    run_chain(1_000_000);
}

#[test]
fn history_must_match_the_current_schema() {
    let schemas = schemas();
    let json = history(&schemas);
    let error = Migrations::new(&versions(&json), STEPS, &schema("label", "Text"))
        .err()
        .unwrap();
    assert!(error.to_string().contains("newest schema history file"));
}

#[test]
fn invalid_migrations_leave_the_files_untouched() {
    fn wrong_type(m: &mut Migration<'_>) -> Result<()> {
        m.rows(ITEMS, |old, new| {
            old.drop("time")?;
            new.set("label", 17)
        })
    }
    fn lost_field(m: &mut Migration<'_>) -> Result<()> {
        m.rows(ITEMS, |old, new| {
            assert!(old.get("time").is_some());
            new.set("label", "new data")
        })
    }
    fn unmapped(_: &mut Migration<'_>) -> Result<()> {
        Ok(())
    }
    let scratch = Scratch::new("invalid");
    let schemas = schemas();
    let json = history(&schemas);
    seed(&scratch.0, &schemas[0], 1);
    let log = scratch.0.join("log-1");
    fs::OpenOptions::new()
        .append(true)
        .open(&log)
        .unwrap()
        .write_all(b"x")
        .unwrap();
    let before = fs::read(&log).unwrap();
    for (run, details) in [
        (
            wrong_type as fn(&mut Migration<'_>) -> Result<()>,
            &["Example.Items~1", "label", "string"][..],
        ),
        (
            lost_field,
            &[
                "Example.Items~1",
                "Old field time was neither copied nor dropped",
            ][..],
        ),
        (unmapped, &["Changed declaration was not mapped"][..]),
    ] {
        let steps = [Step { ..STEPS[0] }, Step { run, ..STEPS[1] }];
        let migrations = Migrations::new(&versions(&json), &steps, &schemas[2]).unwrap();
        let message = migrate(&scratch.0, &schemas[2], &migrations)
            .err()
            .unwrap()
            .to_string();
        assert!(message.contains(ITEMS), "{message}");
        for detail in details {
            assert!(message.contains(detail), "{message}");
        }
        assert_eq!(fs::read(&log).unwrap(), before);
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 2);
    }
}

#[test]
fn exact_history_runs_the_step_and_ambiguous_additive_history_refuses() {
    fn replace_label(m: &mut Migration<'_>) -> Result<()> {
        m.rows(ITEMS, |old, new| {
            old.drop("label")?;
            new.set("time", 7)
        })
    }

    let original = schema("label", "Label");
    let mut later = original.clone();
    let mut added = schema("note", "Text").blocks.remove(0).row.fields.remove(0);
    added.optional = true;
    later.blocks[0].row.fields.push(added.clone());
    let mut inexact = later.clone();
    inexact.blocks[0].row.fields.swap(0, 1);
    let mut current = later.clone();
    added.name = "anotherNote".into();
    current.blocks[0].row.fields.push(added);
    let schemas = [original, schema("time", "Time"), later, current];
    let json = schemas.each_ref().map(|schema| schema.to_json().unwrap());
    let versions = std::array::from_fn::<_, 4, _>(|index| SchemaVersion {
        version: ["0001", "0002", "0003", "0004"][index],
        json: &json[index],
    });
    let steps = [
        Step {
            run: replace_label,
            ..STEPS[0]
        },
        Step { ..STEPS[1] },
    ];
    let migrations = Migrations::new(&versions, &steps, &schemas[3]).unwrap();
    for (label, source) in [("exact", &schemas[0]), ("ambiguous", &inexact)] {
        let scratch = Scratch::new(label);
        seed_rows(&scratch.0, source, 1, |_| {
            object(vec![("label", Value::String("old".into()))])
        });
        let result = migrate(&scratch.0, &schemas[3], &migrations);
        let expected = if label == "exact" {
            drop(result.unwrap());
            "7"
        } else {
            let error = result.err().unwrap().to_string();
            assert!(
                error.contains("Ambiguous stored schema")
                    && error.contains("0001")
                    && error.contains("0003"),
                "{error}"
            );
            "old"
        };
        assert_eq!(
            read_state(&scratch.0).unwrap().state.blocks[ITEMS].rows[&format!("{ITEMS}~1")]
                .required_field("label"),
            Ok(&Value::String(expected.into())),
        );
    }
}

struct OrdinaryJournal(Box<dyn Journal>);

impl Journal for OrdinaryJournal {
    fn store_id(&self) -> std::result::Result<[u8; 16], JournalError> {
        self.0.store_id()
    }
    fn load_state(&mut self) -> std::result::Result<Option<LoadedState>, LoadError> {
        self.0.load_state()
    }
    fn append(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> std::result::Result<(), JournalError> {
        self.0.append(sequence, schema, commit, checkpoint)
    }
    fn sync(&mut self) -> std::result::Result<u64, JournalError> {
        self.0.sync()
    }
    fn checkpoint(&mut self, snapshot: &Snapshot) -> std::result::Result<(), JournalError> {
        self.0.checkpoint(snapshot)
    }
}

#[test]
fn an_ordinary_file_journal_wrapper_refuses_before_loading_or_repairing() {
    let scratch = Scratch::new("ordinary-wrapper");
    let schemas = schemas();
    let json = history(&schemas);
    let migrations = Migrations::new(&versions(&json), STEPS, &schemas[2]).unwrap();
    seed(&scratch.0, &schemas[0], 1);
    let log = scratch.0.join("log-1");
    fs::OpenOptions::new()
        .append(true)
        .open(&log)
        .unwrap()
        .write_all(b"x")
        .unwrap();
    let before = fs::read(&log).unwrap();
    let wrapped = OrdinaryJournal(open(&scratch.0, OpenMode::Existing).unwrap());
    let (store, wire) = install();
    let error = store
        .open_journal_with_migrations(
            Box::new(wrapped),
            &wire,
            schemas[2].clone(),
            &[],
            Some(&migrations),
        )
        .err()
        .unwrap();
    assert_eq!(
        error,
        LoadError::Journal(JournalError::MigrationUnsupported)
    );
    assert_eq!(fs::read(&log).unwrap(), before);
}

#[test]
fn a_retry_checks_the_rollback_copy_before_publishing() {
    let schemas = schemas();
    let json = history(&schemas);
    let migrations = Migrations::new(&versions(&json), STEPS, &schemas[2]).unwrap();
    for case in ["corrupt", "other-store", "wrong-sequence", "wrong-schema"] {
        let scratch = Scratch::new(case);
        seed(&scratch.0, &schemas[0], 1);
        let sequence = if case == "wrong-schema" { 2 } else { 1 };
        let archive = scratch.0.join(format!("before-migration-{sequence}"));
        fs::create_dir(&archive).unwrap();
        let source_log = scratch.0.join("log-1");
        match case {
            "corrupt" => fs::write(archive.join("log-1"), b"bad journal").unwrap(),
            "other-store" => seed(&archive, &schemas[0], 1),
            "wrong-sequence" => {
                fs::copy(&source_log, archive.join("log-1")).unwrap();
                let mut journal = open(&archive, OpenMode::Existing).unwrap();
                journal.load_state().unwrap();
                journal
                    .append(
                        2,
                        &schemas[0],
                        &ChangeSet {
                            request: "extra".into(),
                            now: 10,
                            trace: TraceId(1),
                            changes: vec![],
                        },
                        None,
                    )
                    .unwrap();
                journal.sync().unwrap();
            }
            "wrong-schema" => {
                fs::copy(&source_log, archive.join("log-1")).unwrap();
                let commit = ChangeSet {
                    request: "extra".into(),
                    now: 10,
                    trace: TraceId(1),
                    changes: vec![],
                };
                let mut source = open(&scratch.0, OpenMode::Existing).unwrap();
                source.load_state().unwrap();
                source.append(2, &schemas[0], &commit, None).unwrap();
                source.sync().unwrap();
                let mut backup = open(&archive, OpenMode::Existing).unwrap();
                backup.load_state().unwrap();
                let snapshot = Snapshot {
                    state: vec![
                        Change::Counter {
                            block: ITEMS.into(),
                            last: 2,
                        },
                        Change::Row {
                            block: ITEMS.into(),
                            id: format!("{ITEMS}~1"),
                            value: Some(object(vec![("time", Value::Integer(1))])),
                        },
                    ],
                };
                backup
                    .append(2, &schemas[1], &commit, Some(&snapshot))
                    .unwrap();
                backup.sync().unwrap();
            }
            _ => unreachable!(),
        }
        let error = migrate(&scratch.0, &schemas[2], &migrations)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("verify migration backup"), "{case}: {error}");
        assert_eq!(read_state(&scratch.0).unwrap().last_sequence, sequence);
        assert!(!scratch.0.join(format!("log-{}", sequence + 1)).exists());
    }
}

#[path = "migrations/relationship_shapes.rs"]
mod relationship_shapes;
