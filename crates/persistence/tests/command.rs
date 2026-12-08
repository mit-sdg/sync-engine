use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

use persistence::OpenMode;

use engine::{
    TraceId,
    persistence::{
        Block, BlockKind, Change, ChangeSet, Collection, Journal, JournalError, SchemaDescription,
        Snapshot,
    },
    wire::Value,
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "persistence-command-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn cli(command: &str, path: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_persistence"))
        .arg(command)
        .arg(path)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn refuses_a_lock_held_by_another_process() {
    let dir = Directory::new();
    let held = persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "lock_child", "--nocapture"])
        .env("PERSISTENCE_TEST_LOCK", &dir.0)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("child confirmed lock")
    );
    drop(held);
    assert!(persistence::open(&dir.0, OpenMode::CreateIfMissing).is_ok());
}

#[test]
fn lock_child() {
    if let Some(directory) = std::env::var_os("PERSISTENCE_TEST_LOCK") {
        assert!(matches!(
            persistence::open(Path::new(&directory), OpenMode::CreateIfMissing),
            Err(JournalError::Locked { file }) if file == Path::new(&directory).join("LOCK")
        ));
        println!("child confirmed lock");
    }
}

fn changes(number: u64) -> Vec<Change> {
    let block = "Example.Items";
    vec![
        Change::Counter {
            block: block.into(),
            last: number,
        },
        Change::Row {
            block: block.into(),
            id: format!("{block}~{number}"),
            value: Some(Value::Object(vec![(
                "number".into(),
                Value::Integer(number.into()),
            )])),
        },
    ]
}

fn append(journal: &mut dyn Journal, schema: &SchemaDescription, number: u64) {
    journal
        .append(
            number,
            schema,
            &ChangeSet {
                request: "add".into(),
                now: 100 + number,
                trace: TraceId(number - 1),
                changes: changes(number),
            },
            None,
        )
        .unwrap();
    journal.sync().unwrap();
}

#[test]
fn inspects_and_recovers_a_copy_taken_during_append() {
    let source = Directory::new();
    let backup = Directory::new();
    let schema = SchemaDescription {
        blocks: vec![Block {
            name: "Example.Items".into(),
            kind: BlockKind::Owned(Collection::Set),
            row: Default::default(),
        }],
        ..Default::default()
    };
    let mut journal = persistence::open(&source.0, OpenMode::CreateIfMissing).unwrap();
    assert_eq!(journal.load_state().unwrap(), None);
    append(journal.as_mut(), &schema, 1);
    journal.checkpoint(&Snapshot { state: changes(1) }).unwrap();
    append(journal.as_mut(), &schema, 2);
    let active = source.0.join("log-2");
    let acknowledged = fs::read(&active).unwrap();
    append(journal.as_mut(), &schema, 3);
    let complete = fs::read(&active).unwrap();
    // Pause the third append inside its payload while the copier reads the active file.
    drop(journal);
    fs::write(&active, &acknowledged).unwrap();
    let mut writer = OpenOptions::new().append(true).open(&active).unwrap();
    let split = acknowledged.len() + 24;
    writer
        .write_all(&complete[acknowledged.len()..split])
        .unwrap();
    for name in ["log-1", "log-2", "snap-1"] {
        fs::copy(source.0.join(name), backup.0.join(name)).unwrap();
    }
    writer.write_all(&complete[split..]).unwrap();
    writer.sync_data().unwrap();

    let verify = cli("verify", &backup.0, &[]);
    assert!(verify.status.success(), "{verify:?}");
    assert_eq!(verify.stdout, b"Recoverable through sequence 2\n");
    let warning = String::from_utf8(verify.stderr).unwrap();
    assert!(
        warning.contains("log-2")
            && warning.contains("sequence 3")
            && warning.contains("dropped sequences 3 through 3")
    );
    assert_eq!(
        fs::metadata(backup.0.join("log-2")).unwrap().len() as usize,
        split
    );
    assert!(!backup.0.join("LOCK").exists());

    let log = cli("log", &backup.0, &[]);
    assert!(log.status.success(), "{log:?}");
    assert_eq!(log.stdout, b"{\"sequence\":1,\"request\":\"add\",\"time\":101,\"trace\":0}\n{\"sequence\":2,\"request\":\"add\",\"time\":102,\"trace\":1}\n");
    let dump = cli("dump", &backup.0, &["--until", "1"]);
    assert!(dump.status.success(), "{dump:?}");
    assert_eq!(dump.stdout, b"{\"sequence\":1,\"state\":{\"Example.Items\":{\"counter\":1,\"rows\":{\"Example.Items~1\":{\"number\":1}}}}}\n");
    assert!(!cli("dump", &backup.0, &["--until", "3"]).status.success());
    let mut journal = persistence::open(&backup.0, OpenMode::CreateIfMissing).unwrap();
    let replay = journal.load_state().unwrap().unwrap();
    assert_eq!(replay.last_trace, TraceId(1));
    assert_eq!(replay.state.blocks["Example.Items"].rows.len(), 2);
    assert_eq!(fs::read(backup.0.join("log-2")).unwrap(), acknowledged);
    drop(journal);

    fs::remove_file(backup.0.join("log-2")).unwrap();
    let incomplete = cli("verify", &backup.0, &[]);
    assert!(!incomplete.status.success());
    assert!(
        String::from_utf8(incomplete.stderr)
            .unwrap()
            .contains("log-2 at byte 0, sequence 2: missing log segment")
    );
}

#[test]
fn drop_unlocks_while_a_forked_child_still_holds_the_descriptor() {
    use std::{
        ffi::{c_int, c_void},
        os::{fd::AsRawFd, unix::net::UnixStream},
    };

    unsafe extern "C" {
        fn fork() -> c_int;
        fn read(fd: c_int, buffer: *mut c_void, size: usize) -> isize;
        fn _exit(status: c_int) -> !;
        fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
    }

    let dir = Directory::new();
    let held = persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap();
    let (mut parent, child) = UnixStream::pair().unwrap();
    let fd = child.as_raw_fd();
    // After fork the child waits using only async-signal-safe system calls.
    let pid = unsafe { fork() };
    if pid == 0 {
        let mut signal = 0_u8;
        unsafe {
            _exit(c_int::from(
                read(fd, std::ptr::from_mut(&mut signal).cast(), 1) != 1,
            ))
        };
    }
    assert!(pid > 0);

    drop(held);
    let reopened = persistence::open(&dir.0, OpenMode::CreateIfMissing);
    let sent = parent.write_all(b"x");
    let mut status = 0;
    assert_eq!(unsafe { waitpid(pid, &mut status, 0) }, pid);
    sent.unwrap();
    assert_eq!(status, 0);
    assert!(reopened.is_ok(), "lock held by forked child");
}

#[test]
fn historical_dump_stops_before_the_next_frame_and_distinguishes_singleton_presence() {
    let dir = Directory::new();
    let schema = SchemaDescription {
        blocks: vec![Block {
            name: "Flag".into(),
            kind: BlockKind::Singleton { required: false },
            row: Default::default(),
        }],
        ..Default::default()
    };
    let mut journal = persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap();
    journal.load_state().unwrap();
    for (sequence, value, expected) in [
        (1, None, r#"{"singleton":false}"#),
        (2, Some(Value::Null), r#"{"singleton":true,"value":null}"#),
        (
            3,
            Some(Value::Object(vec![("note".into(), Value::Bool(true))])),
            r#"{"singleton":true,"value":{"note":true}}"#,
        ),
    ] {
        journal
            .append(
                sequence,
                &schema,
                &ChangeSet {
                    request: "toggle".into(),
                    now: sequence,
                    trace: TraceId(sequence),
                    changes: vec![Change::Singleton {
                        block: "Flag".into(),
                        value,
                    }],
                },
                None,
            )
            .unwrap();
        journal.sync().unwrap();
        let dump = cli("dump", &dir.0, &["--until", &sequence.to_string()]);
        assert!(dump.status.success(), "{dump:?}");
        assert_eq!(
            String::from_utf8(dump.stdout).unwrap(),
            format!("{{\"sequence\":{sequence},\"state\":{{\"Flag\":{expected}}}}}\n")
        );
    }
    drop(journal);

    let log = dir.0.join("log-1");
    let mut bytes = fs::read(&log).unwrap();
    let size = |bytes: &[u8]| 28 + u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let first = size(&bytes);
    let second = first + size(&bytes[first..]);
    bytes[second + 4] ^= 1;
    fs::write(log, bytes).unwrap();
    assert!(cli("dump", &dir.0, &["--until", "1"]).status.success());
    assert!(!cli("dump", &dir.0, &["--until", "2"]).status.success());
}

#[test]
fn verify_checks_owned_identity_counters() {
    for counter in [None, Some(1)] {
        let directory = Directory::new();
        let schema = SchemaDescription {
            blocks: vec![Block {
                name: "Example.Items".into(),
                kind: BlockKind::Owned(Collection::Set),
                row: Default::default(),
            }],
            ..Default::default()
        };
        let mut journal = persistence::open(&directory.0, OpenMode::CreateIfMissing).unwrap();
        journal.load_state().unwrap();
        let mut state = changes(2);
        match counter {
            None => {
                state.remove(0);
            }
            Some(last) => {
                state[0] = Change::Counter {
                    block: "Example.Items".into(),
                    last,
                }
            }
        }
        journal
            .append(
                1,
                &schema,
                &ChangeSet {
                    request: "add".into(),
                    now: 1,
                    trace: TraceId(0),
                    changes: state,
                },
                None,
            )
            .unwrap();
        journal.sync().unwrap();
        let verify = cli("verify", &directory.0, &[]);
        assert!(!verify.status.success(), "{verify:?}");
        let message = String::from_utf8(verify.stderr).unwrap();
        assert!(
            message.contains(match counter {
                None => "Missing identity counter",
                Some(_) => "Row identity Example.Items~2 is outside its origin counter",
            }),
            "{message}"
        );
    }
}

#[test]
fn verifies_the_target_sequence_of_a_copy_interleaved_with_pruning() {
    use std::{fs::File, io};

    let source = Directory::new();
    let backup = Directory::new();
    let schema = SchemaDescription {
        blocks: vec![Block {
            name: "Example.Items".into(),
            kind: BlockKind::Owned(Collection::Set),
            row: Default::default(),
        }],
        ..Default::default()
    };
    let snapshot = |sequence| {
        let mut state = vec![Change::Counter {
            block: "Example.Items".into(),
            last: sequence,
        }];
        for number in 1..=sequence {
            state.extend(changes(number).into_iter().skip(1));
        }
        Snapshot { state }
    };
    let mut journal = persistence::open(&source.0, OpenMode::CreateIfMissing).unwrap();
    journal.load_state().unwrap();
    for sequence in 1..=2 {
        append(journal.as_mut(), &schema, sequence);
        journal.checkpoint(&snapshot(sequence)).unwrap();
    }
    fs::copy(source.0.join("snap-2"), backup.0.join("snap-2")).unwrap();
    let mut copied_segment = File::open(source.0.join("log-3")).unwrap();
    for sequence in 3..=5 {
        append(journal.as_mut(), &schema, sequence);
        journal.checkpoint(&snapshot(sequence)).unwrap();
    }
    assert!(!source.0.join("snap-2").exists());
    assert!(!source.0.join("log-3").exists());
    let old = cli("dump", &source.0, &["--until", "1"]);
    assert!(!old.status.success(), "{old:?}");
    assert!(
        String::from_utf8_lossy(&old.stderr)
            .contains("Sequence 1 precedes the retained store history")
    );

    assert!(
        !cli("verify", &backup.0, &["--expect", "3"])
            .status
            .success()
    );
    io::copy(
        &mut copied_segment,
        &mut File::create(backup.0.join("log-3")).unwrap(),
    )
    .unwrap();
    let good = cli("verify", &backup.0, &["--expect", "3"]);
    assert!(good.status.success(), "{good:?}");
    assert_eq!(good.stdout, b"Recoverable through sequence 3\n");
    let dump = cli("dump", &backup.0, &[]);
    assert!(dump.status.success(), "{dump:?}");
    let state = String::from_utf8(dump.stdout).unwrap();
    for number in 1..=3 {
        assert!(state.contains(&format!("Example.Items~{number}")));
    }
    let stale = cli("verify", &backup.0, &["--expect", "4"]);
    assert!(!stale.status.success());
    assert!(
        String::from_utf8(stale.stderr)
            .unwrap()
            .contains("Expected sequence 4; last recoverable sequence is 3")
    );
}

#[test]
fn moving_out_the_damaged_generation_recovers_through_the_newer_snapshot() {
    let dir = Directory::new();
    let removed = Directory::new();
    let schema = SchemaDescription {
        blocks: vec![Block {
            name: "Example.Items".into(),
            kind: BlockKind::Owned(Collection::Set),
            row: Default::default(),
        }],
        ..Default::default()
    };
    let mut journal = persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap();
    journal.load_state().unwrap();
    for sequence in 1..=6 {
        append(journal.as_mut(), &schema, sequence);
        if [2, 4].contains(&sequence) {
            let state = changes(sequence)
                .into_iter()
                .take(1)
                .chain((1..=sequence).flat_map(|number| changes(number).into_iter().skip(1)))
                .collect();
            journal.checkpoint(&Snapshot { state }).unwrap();
        }
    }
    drop(journal);

    let old_log = dir.0.join("log-3");
    let mut bytes = fs::read(&old_log).unwrap();
    let header_size = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    bytes[28 + header_size + 4] ^= 1;
    fs::write(old_log, bytes).unwrap();
    let bad = cli("verify", &dir.0, &[]);
    assert!(!bad.status.success(), "{bad:?}");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("sequence 3"));

    for name in ["snap-2", "log-3"] {
        fs::rename(dir.0.join(name), removed.0.join(name)).unwrap();
    }
    let report = cli("verify", &dir.0, &["--expect", "6"]);
    assert_eq!(
        report.stdout, b"Recoverable through sequence 6\n",
        "{report:?}"
    );
    let loaded = persistence::open(&dir.0, OpenMode::Existing)
        .unwrap()
        .load_state()
        .unwrap()
        .unwrap();
    let items = &loaded.state.blocks["Example.Items"];
    assert_eq!(items.rows.len(), 6);
    assert_eq!(
        items.rows["Example.Items~6"],
        Value::Object(vec![("number".into(), Value::Integer(6))])
    );
}

#[test]
fn verify_and_startup_check_a_parameter_rows_allowed_origins_and_counter() {
    use engine::{Key, Relations, Store, Table, TableOrder, TableSource, wire::WireCx};
    let dir = Directory::new();
    let install = |dir: &Directory| {
        let mut store = Store::new().unwrap();
        const ITEMS: Key = Key::new("Items");
        const CACHE: Key = Key::new("Cache");
        let relations = Relations::new(&mut store, &[ITEMS, CACHE]);
        let owner = Table::<()>::new(
            &mut store,
            relations,
            ITEMS,
            TableOrder::Set,
            TableSource::Owned,
            |_, _, _, _| {},
        )
        .unwrap();
        let cache = Table::<()>::new(
            &mut store,
            relations,
            CACHE,
            TableOrder::Set,
            TableSource::Parameter,
            |_, _, _, _| {},
        )
        .unwrap();
        let mut wire = WireCx::default();
        wire.register_origin("Example.Items", owner.origin().unwrap())
            .unwrap();
        owner.persist(&mut store, "Example.Items");
        cache.persist(&mut store, "Example.Cache");
        let mut description = SchemaDescription {
            blocks: vec![Block {
                name: "Example.Items".into(),
                kind: BlockKind::Owned(Collection::Set),
                row: Default::default(),
            }],
            ..Default::default()
        };
        description
            .parameters
            .push(("Example.Item".into(), vec!["Example.Items".into()]));
        description.blocks.push(Block {
            name: "Example.Cache".into(),
            kind: BlockKind::Parameter {
                collection: Collection::Set,
                parameter: "Example.Item".into(),
            },
            row: Default::default(),
        });
        (
            store.open_journal(
                persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap(),
                &wire,
                description,
                &[],
            ),
            owner,
            cache,
            wire,
        )
    };
    let (store, owner, cache, _) = install(&dir);
    let mut store = store.unwrap();
    store.startup(1, 0, |_| Ok::<_, ()>(())).unwrap();
    let mut leaked = None;
    assert!(
        store
            .flow(2, 0, |f| {
                leaked = Some(owner.tx(f).add(()));
                Err::<(), ()>(())
            })
            .is_err()
    );
    store
        .flow(3, 0, |f| {
            cache.tx(f).set(leaked.unwrap(), ());
            Ok::<_, ()>(())
        })
        .unwrap();
    drop(store);
    let report = cli("verify", &dir.0, &["--expect", "2"]);
    assert!(report.status.success(), "{report:?}");
    let (store, owner, cache, wire) = install(&dir);
    let mut store = store.unwrap();
    let first = wire
        .decode_identity(
            &Value::String("Example.Items~1".into()),
            &[owner.origin().unwrap()],
        )
        .unwrap();
    store
        .flow(4, 0, |f| {
            assert!(cache.get(f, first).is_some());
            let new = owner.tx(f).add(());
            assert_ne!(new, first);
            assert!(cache.get(f, new).is_none());
            Ok::<_, ()>(())
        })
        .unwrap();
    drop(store);

    let mut original = persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap();
    let replay = original.load_state().unwrap().unwrap();
    let value = &replay.state.blocks["Example.Cache"].rows["Example.Items~1"];
    for (origin, last, reason) in [
        ("Example.Items", 0, "is outside its origin counter"),
        ("Example.Teachers", 1, "has an origin outside its parameter"),
    ] {
        let invalid = Directory::new();
        let mut schema = replay.state.schema.clone();
        let mut changes = vec![Change::Counter {
            block: "Example.Items".into(),
            last,
        }];
        if origin == "Example.Teachers" {
            schema.blocks.push(Block {
                name: origin.into(),
                kind: BlockKind::Owned(Collection::Set),
                row: Default::default(),
            });
            changes.push(Change::Counter {
                block: origin.into(),
                last,
            });
        }
        changes.push(Change::Row {
            block: "Example.Cache".into(),
            id: format!("{origin}~1"),
            value: Some(value.clone()),
        });
        let mut journal = persistence::open(&invalid.0, OpenMode::CreateIfMissing).unwrap();
        journal.load_state().unwrap();
        journal
            .append(
                1,
                &schema,
                &ChangeSet {
                    request: "test".into(),
                    now: 0,
                    trace: TraceId(0),
                    changes,
                },
                None,
            )
            .unwrap();
        journal.sync().unwrap();
        drop(journal);

        let report = cli("verify", &invalid.0, &[]);
        assert!(!report.status.success(), "{report:?}");
        let reason = format!("Row identity {origin}~1 {reason}");
        assert!(
            String::from_utf8_lossy(&report.stderr).contains(&reason),
            "{report:?}"
        );
        let error = install(&invalid).0.err().unwrap();
        assert!(error.to_string().contains(&reason), "{error}");
    }
}

#[test]
fn origin_alias_keeps_the_stored_row_and_counter_under_the_same_name() {
    use engine::{
        Key, Relations, Store, Table, TableOrder, TableSource,
        application::{Aliases, register_origin},
        persistence::Alias,
        wire::WireCx,
    };
    let dir = Directory::new();
    let aliases = [Alias {
        original: "Old.Items",
        current: "Example.Items",
    }];
    let install = |name: &str, aliases: &[Alias<'_>]| {
        let mut store = Store::new().unwrap();
        const ITEMS: Key = Key::new("Items");
        let relations = Relations::new(&mut store, &[ITEMS]);
        let items = Table::<()>::new(
            &mut store,
            relations,
            ITEMS,
            TableOrder::Set,
            TableSource::Owned,
            |_, _, _, _| {},
        )
        .unwrap();
        let mut wire = WireCx::default();
        let origin = items.origin().unwrap();
        register_origin(
            &mut wire,
            name,
            origin,
            &Aliases {
                origins: &[],
                stored: aliases,
            },
        )
        .unwrap();
        items.persist(&mut store, name);
        let schema = SchemaDescription {
            blocks: vec![Block {
                name: name.into(),
                kind: BlockKind::Owned(Collection::Set),
                row: Default::default(),
            }],
            ..Default::default()
        };
        let store = store
            .open_journal(
                persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap(),
                &wire,
                schema,
                aliases,
            )
            .unwrap();
        (store, items, wire)
    };
    let (mut old, items, _) = install("Old.Items", &[]);
    old.startup(1, 0, |flow| {
        items.tx(flow).add(());
        Ok::<_, ()>(())
    })
    .unwrap();
    drop(old);
    let (mut new, items, wire) = install("Example.Items", &aliases);
    let origin = items.origin().unwrap();
    let old_id = wire
        .decode_identity(&Value::String("Old.Items~1".into()), &[origin])
        .unwrap();
    new.startup(2, 0, |flow| {
        assert!(items.get(flow, old_id).is_some());
        let id = items.tx(flow).add(());
        assert_eq!(
            wire.encode_identity(id),
            Value::String("Old.Items~2".into())
        );
        Ok::<_, ()>(())
    })
    .unwrap();
    new.flow(3, 0, |flow| {
        assert!(items.tx(flow).remove(old_id));
        Ok::<_, ()>(())
    })
    .unwrap();
    let expected = new.snapshot(&wire).unwrap();
    drop(new);
    let report = cli("verify", &dir.0, &["--expect", "3"]);
    assert!(report.status.success(), "{report:?}");
    let (new, _, wire) = install("Example.Items", &aliases);
    assert_eq!(new.snapshot(&wire).unwrap(), expected);
    assert_eq!(
        expected.state,
        [
            Change::Counter {
                block: "Example.Items".into(),
                last: 2
            },
            Change::Row {
                block: "Example.Items".into(),
                id: "Example.Items~2".into(),
                value: Some(Value::Null)
            },
        ]
    );
}

#[test]
fn dump_has_room_for_a_storable_row_with_61_nested_lists() {
    let dir = Directory::new();
    let schema = SchemaDescription {
        blocks: vec![Block {
            name: "Example.Items".into(),
            kind: BlockKind::Owned(Collection::Set),
            row: Default::default(),
        }],
        ..Default::default()
    };
    let mut journal = persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap();
    journal.load_state().unwrap();
    let value = (0..61).fold(Value::Null, |value, _| Value::List(vec![value]));
    let mut changes = changes(1);
    let Change::Row { value: row, .. } = &mut changes[1] else {
        unreachable!();
    };
    *row = Some(value.clone());
    journal
        .append(
            1,
            &schema,
            &ChangeSet {
                changes,
                now: 0,
                trace: TraceId(0),
                request: "deep row".into(),
            },
            None,
        )
        .unwrap();
    journal.sync().unwrap();
    drop(journal);

    let loaded = persistence::open(&dir.0, OpenMode::CreateIfMissing)
        .unwrap()
        .load_state()
        .unwrap()
        .unwrap();
    assert_eq!(
        loaded.state.blocks["Example.Items"].rows["Example.Items~1"],
        value
    );
    assert!(cli("verify", &dir.0, &[]).status.success());
    let dump = cli("dump", &dir.0, &[]);
    assert!(dump.status.success(), "{dump:?}");
    assert_eq!(
        String::from_utf8(dump.stdout).unwrap(),
        format!(
            "{{\"sequence\":1,\"state\":{{\"Example.Items\":{{\"counter\":1,\"rows\":{{\"Example.Items~1\":{}null{}}}}}}}}}\n",
            "[".repeat(61),
            "]".repeat(61)
        ),
    );
}

#[test]
fn verify_and_startup_both_refuse_a_cleared_required_singleton() {
    use engine::{Key, Relations, Required, Store, wire::WireCx};
    let dir = Directory::new();
    let schema = SchemaDescription {
        blocks: vec![Block {
            name: "Config".into(),
            kind: BlockKind::Singleton { required: true },
            row: Default::default(),
        }],
        ..Default::default()
    };
    let mut journal = persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap();
    journal.load_state().unwrap();
    for (trace, value) in [(0, Some(Value::Null)), (1, None)] {
        journal
            .append(
                trace + 1,
                &schema,
                &ChangeSet {
                    request: "test".into(),
                    now: trace,
                    trace: TraceId(trace),
                    changes: vec![Change::Singleton {
                        block: "Config".into(),
                        value,
                    }],
                },
                None,
            )
            .unwrap();
        journal.sync().unwrap();
    }
    drop(journal);

    let report = cli("verify", &dir.0, &["--expect", "2"]);
    assert!(!report.status.success(), "{report:?}");
    let reason = "Cannot load Config: Expected a required singleton row";
    assert!(String::from_utf8_lossy(&report.stderr).contains(reason));

    let mut store = Store::new().unwrap();
    const CONFIG: Key = Key::new("Config");
    let relations = Relations::new(&mut store, &[CONFIG]);
    Required::new(&mut store, relations, CONFIG, (), |_, _| {}).persist(&mut store, "Config");
    let error = store
        .open_journal(
            persistence::open(&dir.0, OpenMode::CreateIfMissing).unwrap(),
            &WireCx::default(),
            schema,
            &[],
        )
        .err()
        .unwrap();
    assert!(error.to_string().contains(reason), "{error}");
}
