use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fs,
    io::{Read, Seek},
    os::unix::fs::{MetadataExt, PermissionsExt},
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
};

use engine::persistence::Change;

use super::*;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "persistence-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn journal(&self) -> Box<dyn Journal> {
        open(&self.0).unwrap()
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn commit(number: u64) -> ChangeSet {
    ChangeSet {
        request: "write".into(),
        now: number,
        trace: TraceId(number - 1),
        changes: vec![Change::Counter {
            block: "Example.Items".into(),
            last: number,
        }],
    }
}

fn schema() -> SchemaDescription {
    SchemaDescription {
        blocks: vec![engine::persistence::Block {
            name: "Example.Items".into(),
            kind: engine::persistence::BlockKind::Owned(engine::persistence::Collection::Set),
            row: Default::default(),
        }],
        ..Default::default()
    }
}

fn snapshot(number: u64) -> Snapshot {
    Snapshot {
        state: commit(number).changes,
    }
}

fn append(journal: &mut dyn Journal, number: u64) {
    journal.append(&schema(), &commit(number), None).unwrap();
}

fn populated(dir: &Directory, count: u64) -> Box<dyn Journal> {
    let mut journal = dir.journal();
    assert_eq!(journal.load().unwrap(), None);
    for number in 1..=count {
        append(journal.as_mut(), number);
    }
    journal
}

fn last(dir: &Directory) -> u64 {
    dir.journal()
        .load()
        .unwrap()
        .map_or(0, |replay| replay.last_trace.0 + 1)
}

#[test]
fn every_cut_in_the_last_record_discards_only_that_record() {
    let source = Directory::new();
    let cut = Directory::new();
    let log = source.0.join("log-1");
    let mut journal = populated(&source, 1);
    let start = fs::metadata(&log).unwrap().len() as usize;
    append(journal.as_mut(), 2);
    let bytes = fs::read(log).unwrap();
    for end in start..bytes.len() {
        let data = cut.0.join("log-1");
        fs::write(&data, &bytes[..end]).unwrap();
        let replay = cut.journal().load().unwrap().unwrap();
        assert_eq!(replay.changes, vec![commit(1)], "cut at {end}");
        assert_eq!(fs::metadata(data).unwrap().len() as usize, start);
    }
}

fn corrupt_at(dir: &Directory, filename: &str, offset: usize, sequence: u64) {
    let error = dir.journal().load().unwrap_err();
    let JournalError::Corrupt { at, .. } = error else {
        panic!("{error}")
    };
    assert_eq!(at.file, dir.0.join(filename));
    assert_eq!(at.offset, offset as u64);
    assert_eq!(at.sequence, sequence);
}

#[test]
fn middle_checksum_and_length_damage_and_a_checksummed_gap_are_fatal() {
    let dir = Directory::new();
    drop(populated(&dir, 3));
    let log = dir.0.join("log-1");
    let bytes = fs::read(&log).unwrap();
    let first = frame::read(&bytes).unwrap().size;
    let middle = first + frame::read(&bytes[first..]).unwrap().size;
    for position in [middle + 3, middle + 4, middle + frame::PREFIX + 10] {
        let mut damaged = bytes.clone();
        damaged[position] ^= 0x80;
        fs::write(&log, &damaged).unwrap();
        corrupt_at(&dir, "log-1", middle, 2);
        assert_eq!(fs::read(&log).unwrap(), damaged);
    }
    let mut gap = bytes[..middle].to_vec();
    let record = frame::read(&bytes[middle..]).unwrap();
    gap.extend(frame::encode(3, record.payload).unwrap());
    fs::write(log, gap).unwrap();
    corrupt_at(&dir, "log-1", middle, 2);
}

#[test]
fn bad_final_checksum_is_truncated_but_bad_checksummed_json_is_fatal() {
    let dir = Directory::new();
    drop(populated(&dir, 2));
    let log = dir.0.join("log-1");
    let mut bytes = fs::read(&log).unwrap();
    let first = frame::read(&bytes).unwrap().size;
    let second = first + frame::read(&bytes[first..]).unwrap().size;
    bytes[second + 4] ^= 1;
    fs::write(&log, &bytes).unwrap();
    assert_eq!(last(&dir), 1);
    bytes.truncate(second);
    bytes.extend(frame::encode(2, b"{}").unwrap());
    fs::write(log, &bytes).unwrap();
    corrupt_at(&dir, "log-1", second, 2);
}

#[test]
fn falls_back_to_previous_snapshot_and_retains_two_generations() {
    let dir = Directory::new();
    let mut journal = populated(&dir, 1);
    for number in 1..=3 {
        journal.checkpoint(&snapshot(number)).unwrap();
        append(journal.as_mut(), number + 1);
    }
    drop(journal);
    let catalog = catalog(&dir.0).unwrap();
    assert_eq!(
        catalog
            .snapshots
            .iter()
            .map(|file| file.sequence)
            .collect::<Vec<_>>(),
        [2, 3]
    );
    assert_eq!(
        catalog
            .logs
            .iter()
            .map(|file| file.sequence)
            .collect::<Vec<_>>(),
        [3, 4]
    );
    let path = dir.0.join("snap-3");
    let mut damaged = fs::read(&path).unwrap();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    fs::write(path, damaged).unwrap();
    let replay = dir.journal().load().unwrap().unwrap();
    assert_eq!(replay.snapshot, Some(snapshot(2)));
    assert_eq!(replay.changes, vec![commit(3), commit(4)]);
}

#[test]
fn transition_checkpoint_is_retained_without_a_duplicate_snapshot() {
    let dir = Directory::new();
    let mut journal = populated(&dir, 1);
    journal.checkpoint(&snapshot(1)).unwrap();
    let mut new = schema();
    new.concepts.push(("New".into(), "New".into()));
    journal
        .append(&new, &commit(2), Some(&snapshot(2)))
        .unwrap();
    journal.append(&new, &commit(3), None).unwrap();
    drop(journal);
    assert!(!dir.0.join("snap-2").exists());
    assert!(!dir.0.join("log-3").exists());
    let replay = dir.journal().load().unwrap().unwrap();
    assert_eq!(replay.schema, new);
    assert_eq!(replay.snapshot, Some(snapshot(2)));
    assert_eq!(replay.changes, vec![commit(3)]);
}

#[test]
fn a_foreign_segment_or_a_missing_successor_refuses_to_load() {
    let dir = Directory::new();
    let other = Directory::new();
    for dir in [&dir, &other] {
        let mut journal = populated(dir, 1);
        journal.checkpoint(&snapshot(1)).unwrap();
    }
    fs::copy(other.0.join("log-2"), dir.0.join("log-2")).unwrap();
    let error = dir.journal().load().unwrap_err();
    assert!(
        matches!(error, JournalError::OtherStore { at } if at.file == dir.0.join("log-2") && at.offset == 0 && at.sequence == 2)
    );
    fs::remove_file(dir.0.join("log-2")).unwrap();
    corrupt_at(&dir, "log-2", 0, 2);
}

#[test]
fn published_files_are_private() {
    let dir = Directory::new();
    let mut journal = populated(&dir, 1);
    journal.checkpoint(&snapshot(1)).unwrap();
    for file in fs::read_dir(&dir.0).unwrap() {
        let mode = file.unwrap().metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }
}

#[derive(Default)]
struct Durable {
    names: BTreeMap<PathBuf, u64>,
    data: BTreeMap<u64, Vec<u8>>,
}

// File contents survive only a data sync; directory entries survive only a directory sync.
struct CrashDisk {
    dir: PathBuf,
    fail_at: usize,
    after: bool,
    calls: Cell<usize>,
    durable: RefCell<Durable>,
}

impl CrashDisk {
    fn new(dir: &Path, fail_at: usize, after: bool) -> Rc<Self> {
        let disk = Rc::new(Self {
            dir: dir.into(),
            fail_at,
            after,
            calls: Cell::new(0),
            durable: RefCell::default(),
        });
        disk.capture_directory().unwrap();
        let names = disk.durable.borrow().names.clone();
        for (file, inode) in names {
            disk.durable
                .borrow_mut()
                .data
                .insert(inode, fs::read(file).unwrap());
        }
        disk
    }

    fn capture_directory(&self) -> io::Result<()> {
        let mut names = BTreeMap::new();
        for file in fs::read_dir(&self.dir)? {
            let file = file?;
            names.insert(file.path(), file.metadata()?.ino());
        }
        self.durable.borrow_mut().names = names;
        Ok(())
    }

    fn operation(&self, run: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        self.calls.set(self.calls.get() + 1);
        let fail = self.calls.get() == self.fail_at;
        if !fail || self.after {
            run()?;
        }
        if fail {
            Err(io::Error::other("simulated crash"))
        } else {
            Ok(())
        }
    }

    fn crash(&self) {
        let durable = self.durable.borrow();
        for entry in fs::read_dir(&self.dir).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap();
        }
        for (path, inode) in &durable.names {
            let bytes = durable.data.get(inode).map_or(&[][..], Vec::as_slice);
            fs::write(path, bytes).unwrap();
        }
    }
}

impl FileLayer for Rc<CrashDisk> {
    fn write(&self, file: &mut File, bytes: &[u8]) -> io::Result<()> {
        self.operation(|| Disk.write(file, bytes))
    }
    fn sync_data(&self, file: &File) -> io::Result<()> {
        self.operation(|| {
            Disk.sync_data(file)?;
            let mut reader = file.try_clone()?;
            reader.rewind()?;
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes)?;
            self.durable
                .borrow_mut()
                .data
                .insert(file.metadata()?.ino(), bytes);
            Ok(())
        })
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.operation(|| Disk.rename(from, to))
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        if !path.exists() {
            return Disk.remove(path);
        }
        self.operation(|| Disk.remove(path))
    }
    fn sync_directory(&self, directory: &Path) -> io::Result<()> {
        self.operation(|| {
            Disk.sync_directory(directory)?;
            if directory == self.dir {
                self.capture_directory()?;
            }
            Ok(())
        })
    }
}

fn crash_points(
    prepare: impl Fn(&Directory),
    perform: impl Fn(&mut dyn Journal) -> Result<(), JournalError>,
    check: impl Fn(&Directory, bool),
) {
    for after in [false, true] {
        for boundary in 1.. {
            let dir = Directory::new();
            prepare(&dir);
            let layer = CrashDisk::new(&dir.0, boundary, after);
            let written = (|| {
                let mut journal = FileJournal::open(&dir.0, layer.clone())?;
                journal.load()?;
                let result = perform(&mut journal);
                if result.is_err() {
                    let calls = layer.calls.get();
                    assert_eq!(
                        journal.append(&schema(), &commit(9), None),
                        Err(JournalError::Unavailable)
                    );
                    assert_eq!(
                        layer.calls.get(),
                        calls,
                        "a fatal write or sync was retried"
                    );
                }
                result
            })()
            .is_ok();
            layer.crash();
            check(&dir, written);
            if written {
                break;
            }
            assert_eq!(boundary, layer.calls.get());
        }
    }
}

#[test]
fn crash_at_every_initial_publication_boundary() {
    crash_points(
        |_| {},
        |journal| journal.append(&schema(), &commit(1), None),
        |dir, written| {
            let count = last(dir);
            assert!(count == 1 || (!written && count == 0));
            if count == 1 {
                let replay = dir.journal().load().unwrap().unwrap();
                assert_eq!(replay.changes, [commit(1)]);
            }
        },
    );
}

#[test]
fn crash_at_every_append_boundary() {
    crash_points(
        |dir| drop(populated(dir, 1)),
        |journal| journal.append(&schema(), &commit(2), None),
        |dir, written| {
            let count = last(dir);
            assert!(count == 2 || (!written && count == 1));
            let replay = dir.journal().load().unwrap().unwrap();
            assert_eq!(replay.changes, (1..=count).map(commit).collect::<Vec<_>>());
        },
    );
}

#[test]
fn crash_at_every_snapshot_and_pruning_boundary() {
    crash_points(
        |dir| {
            let mut journal = populated(dir, 1);
            journal.checkpoint(&snapshot(1)).unwrap();
            append(journal.as_mut(), 2);
            journal.checkpoint(&snapshot(2)).unwrap();
            append(journal.as_mut(), 3);
        },
        |journal| journal.checkpoint(&snapshot(3)),
        |dir, _| {
            assert_eq!(last(dir), 3);
            let replay = dir.journal().load().unwrap().unwrap();
            assert_eq!(
                replay
                    .changes
                    .last()
                    .map(|commit| commit.changes.as_slice())
                    .or_else(|| replay
                        .snapshot
                        .as_ref()
                        .map(|snapshot| snapshot.state.as_slice())),
                Some(snapshot(3).state.as_slice()),
            );
        },
    );
}

#[test]
fn crash_at_every_schema_transition_boundary() {
    let mut new = schema();
    new.concepts.push(("New".into(), "New".into()));
    crash_points(
        |dir| {
            let mut journal = populated(dir, 1);
            journal.checkpoint(&snapshot(1)).unwrap();
        },
        |journal| journal.append(&new, &commit(2), Some(&snapshot(2))),
        |dir, written| {
            let replay = dir.journal().load().unwrap().unwrap();
            if replay.last_trace == TraceId(1) {
                assert_eq!(replay.schema, new);
                assert_eq!(replay.snapshot, Some(snapshot(2)));
            } else {
                assert!(!written);
                assert_eq!(replay.last_trace, TraceId(0));
                assert_eq!(replay.schema, schema());
                assert_eq!(replay.snapshot, Some(snapshot(1)));
            }
        },
    );
}

#[test]
fn damaged_interior_frame_is_fatal_with_reordered_or_damaged_successor() {
    for reordered in [true, false] {
        let dir = Directory::new();
        drop(populated(&dir, 3));
        let p = dir.0.join("log-1");
        let mut b = fs::read(&p).unwrap();
        let one = frame::read(&b).unwrap().size;
        let two = one + frame::read(&b[one..]).unwrap().size;
        let three = two + frame::read(&b[two..]).unwrap().size;
        if reordered {
            let mut v = codec::commit_value(&commit(3), None);
            if let engine::wire::Value::Object(f) = &mut v {
                f.rotate_left(1);
            }
            b.truncate(three);
            b.extend(frame::encode(3, &codec::encode(&v).unwrap()).unwrap());
            fs::write(&p, &b).unwrap();
            assert_eq!(last(&dir), 3);
        } else {
            b[three + 4] ^= 1;
        }
        b[two + 4] ^= 1;
        fs::write(&p, &b).unwrap();
        corrupt_at(&dir, "log-1", two, 2);
        assert_eq!(fs::read(p).unwrap(), b);
    }
}

#[test]
fn owned_rows_only_commit_with_an_allocated_identity_and_its_counter() {
    use engine::{
        Failure, Key, Ref, Relations, Store, Table, TableOrder, TableSource,
        wire::{Value, WireCx},
    };
    let dir = Directory::new();
    let install = || {
        let mut store = Store::new().unwrap();
        const ITEMS: Key = Key::new("Items");
        let relations = Relations::new(&mut store, &[ITEMS]);
        let table = Table::<()>::new(
            &mut store,
            relations,
            ITEMS,
            TableOrder::Set,
            TableSource::Owned,
            |_, _, _, _| {},
        )
        .unwrap();
        let mut wire = WireCx::default();
        let origin = table.origin().unwrap();
        wire.register_origin("Example.Items", origin).unwrap();
        table.persist(&mut store, "Example.Items");
        (
            store
                .open_journal(dir.journal(), &wire, schema(), &[])
                .unwrap(),
            table,
            wire,
        )
    };
    let (mut store, table, wire) = install();
    store.startup(1, 0, |_| Ok::<_, ()>(())).unwrap();
    let future: Ref = wire
        .decode_identity(
            &Value::String("Example.Items~7".into()),
            &[table.origin().unwrap()],
        )
        .unwrap();
    assert!(matches!(
        store.flow(2, 0, |flow| {
            table.tx(flow).set(future, ());
            Ok::<_, ()>(())
        }),
        Err(Failure::Fault(_))
    ));

    let mut leaked = None;
    assert_eq!(
        store.flow(3, 0, |flow| {
            leaked = Some(table.tx(flow).add(()));
            Err::<(), ()>(())
        }),
        Err(Failure::Refused(()))
    );
    store
        .flow(4, 0, |flow| {
            table.tx(flow).set(leaked.unwrap(), ());
            Ok::<_, ()>(())
        })
        .unwrap();
    let state = store.snapshot(&wire).unwrap();
    assert_eq!(
        state.state[0],
        Change::Counter {
            block: "Example.Items".into(),
            last: 1
        }
    );
    drop(store);

    let (store, _, wire) = install();
    assert_eq!(store.snapshot(&wire).unwrap(), state);
    drop(store);
    assert_eq!(last(&dir), 2);
}

#[test]
fn optional_unit_and_raw_values_survive_reopening() {
    use engine::{
        Key, Relations, Store, Table, TableOrder, TableSource,
        wire::{Value, WireCx},
    };
    engine::wire_fields! {
        #[derive(Debug, Clone, PartialEq, Eq)]
        struct Row {
            optional: Option<()> => optional("optional"),
            raw: Value => required("raw"),
        }
    }

    let dir = Directory::new();
    let install = || {
        let mut store = Store::new().unwrap();
        const ITEMS: Key = Key::new("Items");
        let relations = Relations::new(&mut store, &[ITEMS]);
        let table = Table::<Row>::new(
            &mut store,
            relations,
            ITEMS,
            TableOrder::Set,
            TableSource::Owned,
            |_, _, _, _| {},
        )
        .unwrap();
        let mut wire = WireCx::default();
        wire.register_origin("Example.Items", table.origin().unwrap())
            .unwrap();
        table.persist(&mut store, "Example.Items");
        (
            store
                .open_journal(dir.journal(), &wire, schema(), &[])
                .unwrap(),
            table,
            wire,
        )
    };
    let rows = [
        Row {
            optional: Some(()),
            raw: Value::Decimal("1.25".into()),
        },
        Row {
            optional: None,
            raw: Value::String("1.25".into()),
        },
        Row {
            optional: Some(()),
            raw: Value::Object(vec![(
                "$decimal".into(),
                Value::List(vec![
                    Value::Integer(i128::MIN),
                    Value::Decimal("2.5".into()),
                ]),
            )]),
        },
    ];
    let (mut store, table, _) = install();
    store
        .startup(1, 0, |flow| {
            for row in &rows {
                table.tx(flow).add(row.clone());
            }
            Ok::<_, ()>(())
        })
        .unwrap();
    drop(store);

    let (mut store, table, _) = install();
    store
        .read(2, |flow| {
            let read = table.read(flow);
            let actual: Vec<_> = read
                .iter()
                .map(|id| read.get(id).unwrap().clone())
                .collect();
            assert_eq!(actual, rows);
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn recovering_again_after_crashing_between_truncation_and_sync() {
    let dir = Directory::new();
    drop(populated(&dir, 1));
    let path = dir.0.join("log-1");
    let good = fs::read(&path).unwrap();
    let frame = frame::encode(
        2,
        &codec::encode(&codec::commit_value(&commit(2), None)).unwrap(),
    )
    .unwrap();
    let mut partial = good.clone();
    partial.extend(&frame[..frame.len() - 1]);
    fs::write(&path, &partial).unwrap();

    let layer = CrashDisk::new(&dir.0, 3, false);
    let mut journal = FileJournal::open(&dir.0, layer.clone()).unwrap();
    assert!(matches!(
        journal.load(),
        Err(JournalError::Io {
            operation: "sync data",
            ..
        })
    ));
    assert_eq!(fs::read(&path).unwrap(), good);
    drop(journal);
    layer.crash();
    assert_eq!(fs::read(&path).unwrap(), partial);
    assert_eq!(last(&dir), 1);
    assert_eq!(fs::read(path).unwrap(), good);
}

#[test]
fn transition_checkpoint_survives_pruning_and_falls_back_after_snapshot_damage() {
    let dir = Directory::new();
    let mut journal = populated(&dir, 1);
    let mut new = schema();
    new.concepts.push(("New".into(), "New".into()));
    journal
        .append(&new, &commit(2), Some(&snapshot(2)))
        .unwrap();
    assert!(journal.log_growth().is_none());
    journal.append(&new, &commit(3), None).unwrap();
    assert_eq!(journal.log_growth().unwrap().since, 3);
    journal.checkpoint(&snapshot(3)).unwrap();
    assert!(journal.log_growth().is_none());
    drop(journal);
    assert!(!dir.0.join("log-1").exists());
    assert!(dir.0.join("log-2").is_file());

    let snapshot_path = dir.0.join("snap-3");
    let mut damaged = fs::read(&snapshot_path).unwrap();
    *damaged.last_mut().unwrap() ^= 1;
    fs::write(snapshot_path, damaged).unwrap();
    let mut journal = dir.journal();
    let replay = journal.load_for_startup().unwrap().unwrap();
    assert_eq!(replay.schema, new);
    assert_eq!(replay.snapshot, Some(snapshot(2)));
    assert_eq!(replay.changes, [commit(3)]);
    assert_eq!(journal.log_growth().unwrap().since, 3);
}
