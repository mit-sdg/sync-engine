mod background;
mod oracle;
mod order;
mod order_prefixes;
mod recovery_blame;

use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Seek},
    os::unix::fs::{MetadataExt, PermissionsExt},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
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
        open(&self.0, OpenMode::CreateIfMissing).unwrap()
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
    journal
        .append(number, &schema(), &commit(number), None)
        .unwrap();
    assert_eq!(journal.sync().unwrap(), number);
}

fn populated(dir: &Directory, count: u64) -> Box<dyn Journal> {
    let mut journal = dir.journal();
    assert_eq!(journal.load_state().unwrap(), None);
    for number in 1..=count {
        append(journal.as_mut(), number);
    }
    journal
}

fn last(dir: &Directory) -> u64 {
    dir.journal()
        .load_state()
        .unwrap()
        .map_or(0, |replay| replay.last_trace.0 + 1)
}

fn counter(loaded: &LoadedState) -> u64 {
    loaded.state.blocks["Example.Items"].counter.unwrap()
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
        let replay = cut.journal().load_state().unwrap().unwrap();
        assert_eq!(counter(&replay), 1, "cut at {end}");
        assert_eq!(fs::metadata(data).unwrap().len() as usize, start);
    }
}

fn corrupt_at(dir: &Directory, filename: &str, offset: usize, sequence: u64) {
    let error = dir.journal().load_state().unwrap_err();
    let LoadError::Journal(JournalError::Corrupt { at, .. }) = error else {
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
    gap.extend(frame::encode(3, 1, record.payload).unwrap());
    fs::write(log, gap).unwrap();
    corrupt_at(&dir, "log-1", middle, 2);
}

#[test]
fn damaged_length_cannot_hide_a_later_frame() {
    let dir = Directory::new();
    drop(populated(&dir, 3));
    let log = dir.0.join("log-1");
    let mut bytes = fs::read(&log).unwrap();
    let first = frame::read(&bytes).unwrap().size;
    let middle = first + frame::read(&bytes[first..]).unwrap().size;
    let end = middle + frame::read(&bytes[middle..]).unwrap().size;
    assert_eq!(frame::read(&bytes[end..]).unwrap().sequence, 3);
    bytes[middle + 2] ^= 1;
    bytes[middle + 18] ^= 1;
    fs::write(&log, &bytes).unwrap();
    corrupt_at(&dir, "log-1", middle, 2);
    assert_eq!(fs::read(log).unwrap(), bytes);
}

#[test]
fn zero_filled_tail_is_truncated() {
    let dir = Directory::new();
    drop(populated(&dir, 2));
    let log = dir.0.join("log-1");
    let mut bytes = fs::read(&log).unwrap();
    let good = bytes.len();
    for zeros in [20, 512, 4096] {
        bytes.resize(good + zeros, 0);
        fs::write(&log, &bytes).unwrap();
        assert_eq!(last(&dir), 2, "{zeros} zero bytes");
        assert_eq!(fs::metadata(&log).unwrap().len(), good as u64);
    }
    bytes.truncate(good);
    let payload = codec::encode(&codec::commit_value(&commit(3), None)).unwrap();
    let mut third = frame::encode(3, 2, &payload).unwrap();
    third[..30].fill(0);
    bytes.extend(third);
    fs::write(&log, &bytes).unwrap();
    assert_eq!(last(&dir), 2);
    assert_eq!(fs::metadata(log).unwrap().len(), good as u64);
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
    bytes.extend(frame::encode(2, 1, b"{}").unwrap());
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
    let replay = dir.journal().load_state().unwrap().unwrap();
    assert_eq!(replay.source.as_ref().unwrap().file, dir.0.join("snap-2"));
    assert_eq!(replay.last_trace, TraceId(3));
    assert_eq!(counter(&replay), 4);
}

#[test]
fn transition_checkpoint_is_retained_without_a_duplicate_snapshot() {
    let dir = Directory::new();
    let mut journal = populated(&dir, 1);
    journal.checkpoint(&snapshot(1)).unwrap();
    let mut new = schema();
    new.concepts.push(("New".into(), "New".into()));
    journal
        .append(2, &new, &commit(2), Some(&snapshot(2)))
        .unwrap();
    journal.sync().unwrap();
    journal.append(3, &new, &commit(3), None).unwrap();
    journal.sync().unwrap();
    drop(journal);
    assert!(!dir.0.join("snap-2").exists());
    assert!(!dir.0.join("log-3").exists());
    let replay = dir.journal().load_state().unwrap().unwrap();
    assert_eq!(replay.state.schema, new);
    assert_eq!(replay.source.as_ref().unwrap().sequence, 2);
    assert_eq!(replay.last_trace, TraceId(2));
    assert_eq!(counter(&replay), 3);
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
    let error = dir.journal().load_state().unwrap_err();
    assert!(
        matches!(error, LoadError::Journal(JournalError::OtherStore { at }) if at.file == dir.0.join("log-2") && at.offset == 0 && at.sequence == 2)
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

#[derive(Clone, Copy)]
enum Unsynced {
    Discard,
    Prefix,
    Zeros,
    Garbage,
    LostPages(u64),
}

const PAGE: usize = 4096;

// Only synced contents and directory entries are guaranteed to survive.
struct CrashDisk {
    dir: PathBuf,
    fail_at: usize,
    after: bool,
    calls: AtomicUsize,
    durable: Mutex<Durable>,
}

impl CrashDisk {
    fn new(dir: &Path, fail_at: usize, after: bool) -> Arc<Self> {
        let disk = Arc::new(Self {
            dir: dir.into(),
            fail_at,
            after,
            calls: AtomicUsize::new(0),
            durable: Mutex::default(),
        });
        disk.capture_directory().unwrap();
        let names = disk.durable.lock().unwrap().names.clone();
        for (file, inode) in names {
            disk.durable
                .lock()
                .unwrap()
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
        self.durable.lock().unwrap().names = names;
        Ok(())
    }

    fn operation(&self, run: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let fail = self.calls.fetch_add(1, Ordering::Relaxed) + 1 == self.fail_at;
        if !fail || self.after {
            run()?;
        }
        if fail {
            Err(io::Error::other("simulated crash"))
        } else {
            Ok(())
        }
    }

    fn crash(&self, unsynced: Unsynced) {
        let durable = self.durable.lock().unwrap();
        let mut tails = BTreeMap::new();
        if !matches!(unsynced, Unsynced::Discard) {
            for entry in fs::read_dir(&self.dir).unwrap() {
                let entry = entry.unwrap();
                let inode = entry.metadata().unwrap().ino();
                if let Some(saved) = durable.data.get(&inode) {
                    let bytes = fs::read(entry.path()).unwrap();
                    if let Some(tail) = bytes.get(saved.len()..) {
                        tails.insert(inode, tail.to_vec());
                    }
                }
            }
        }
        for entry in fs::read_dir(&self.dir).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap();
        }
        for (path, inode) in &durable.names {
            let bytes = durable.data.get(inode).map_or(&[][..], Vec::as_slice);
            let mut bytes = bytes.to_vec();
            if let Some(tail) = tails.remove(inode) {
                match unsynced {
                    Unsynced::Discard => {}
                    Unsynced::Prefix => bytes.extend_from_slice(&tail[..tail.len() / 2]),
                    Unsynced::Zeros => bytes.resize(bytes.len() + tail.len(), 0),
                    Unsynced::LostPages(mask) => {
                        let synced = bytes.len();
                        bytes.extend(tail.into_iter().enumerate().map(|(index, byte)| {
                            let page = ((synced % PAGE) + index) / PAGE;
                            if mask & (1 << page) == 0 { byte } else { 0 }
                        }));
                    }
                    Unsynced::Garbage => {
                        bytes.extend((0..tail.len()).map(|i| (i as u8).wrapping_mul(53)))
                    }
                }
            }
            fs::write(path, bytes).unwrap();
        }
    }
}

impl FileLayer for Arc<CrashDisk> {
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
                .lock()
                .unwrap()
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
    let prepared = Directory::new();
    prepare(&prepared);
    for after in [false, true] {
        for boundary in 1.. {
            let dir = Directory::new();
            for entry in fs::read_dir(&prepared.0).unwrap() {
                let entry = entry.unwrap();
                fs::copy(entry.path(), dir.0.join(entry.file_name())).unwrap();
            }
            let layer = CrashDisk::new(&dir.0, boundary, after);
            let written = (|| {
                let mut journal =
                    FileJournal::open(&dir.0, OpenMode::CreateIfMissing, layer.clone())
                        .map_err(LoadError::Journal)?;
                journal.load_state()?;
                let result = perform(&mut journal);
                if result.is_err() {
                    let calls = layer.calls.load(Ordering::Relaxed);
                    assert_eq!(journal.sync(), Err(JournalError::Unavailable));
                    assert_eq!(
                        journal.append(9, &schema(), &commit(9), None),
                        Err(JournalError::Unavailable)
                    );
                    assert_eq!(
                        layer.calls.load(Ordering::Relaxed),
                        calls,
                        "a fatal write or sync was retried"
                    );
                }
                result.map_err(LoadError::Journal)
            })()
            .is_ok();
            layer.crash(Unsynced::Discard);
            check(&dir, written);
            if written {
                break;
            }
            assert_eq!(boundary, layer.calls.load(Ordering::Relaxed));
        }
    }
}

#[test]
fn crash_at_every_initial_publication_boundary() {
    crash_points(
        |_| {},
        |journal| {
            journal.append(1, &schema(), &commit(1), None)?;
            journal.sync().map(|_| ())
        },
        |dir, written| {
            let count = last(dir);
            assert!(count == 1 || (!written && count == 0));
            if count == 1 {
                let replay = dir.journal().load_state().unwrap().unwrap();
                assert_eq!(counter(&replay), 1);
            }
        },
    );
}

#[test]
fn crash_at_every_group_commit_boundary() {
    crash_points(
        |dir| drop(populated(dir, 1)),
        |journal| {
            for number in 2..=4 {
                journal.append(number, &schema(), &commit(number), None)?;
            }
            journal.sync().map(|_| ())
        },
        |dir, written| {
            let count = last(dir);
            assert!(count == 4 || (!written && count == 1));
            let replay = dir.journal().load_state().unwrap().unwrap();
            assert_eq!(counter(&replay), count);
        },
    );
}

#[test]
fn dropping_an_unsynced_batch_preserves_the_synced_prefix() {
    let dir = Directory::new();
    drop(populated(&dir, 1));
    let layer = CrashDisk::new(&dir.0, usize::MAX, false);
    let mut journal = FileJournal::open(&dir.0, OpenMode::Existing, layer.clone()).unwrap();
    journal.load_state().unwrap();
    for number in 2..=3 {
        journal
            .append(number, &schema(), &commit(number), None)
            .unwrap();
    }
    assert_eq!(journal.sync().unwrap(), 3);
    for number in 4..=5 {
        journal
            .append(number, &schema(), &commit(number), None)
            .unwrap();
    }
    assert_eq!(
        journal.checkpoint(&snapshot(5)),
        Err(JournalError::Unavailable)
    );
    drop(journal);
    layer.crash(Unsynced::Discard);
    let replay = dir.journal().load_state().unwrap().unwrap();
    assert_eq!(replay.last_sequence, 3);
    assert_eq!(counter(&replay), 3);
}

#[test]
fn crash_can_persist_a_prefix_zeros_or_garbage_from_an_unsynced_append() {
    for unsynced in [Unsynced::Prefix, Unsynced::Zeros, Unsynced::Garbage] {
        let dir = Directory::new();
        drop(populated(&dir, 2));
        let layer = CrashDisk::new(&dir.0, usize::MAX, false);
        let path = dir.0.join("log-1");
        let good = fs::metadata(&path).unwrap().len();
        let mut file = append_file(&path).unwrap();
        let mut third = commit(3);
        third.changes.push(Change::Counter {
            block: "Example.Items".into(),
            last: 4,
        });
        let payload = codec::encode(&codec::commit_value(&third, None)).unwrap();
        let bytes = frame::encode(3, 2, &payload).unwrap();
        layer.write(&mut file, &bytes).unwrap();
        drop(file);
        layer.crash(unsynced);
        assert!(fs::metadata(&path).unwrap().len() > good);
        let replay = dir.journal().load_state().unwrap().unwrap();
        assert_eq!(counter(&replay), 2);
        assert_eq!(fs::metadata(path).unwrap().len(), good);
    }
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
            let replay = dir.journal().load_state().unwrap().unwrap();
            assert_eq!(counter(&replay), 3);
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
        |journal| {
            journal.append(2, &new, &commit(2), Some(&snapshot(2)))?;
            journal.sync().map(|_| ())
        },
        |dir, written| {
            let replay = dir.journal().load_state().unwrap().unwrap();
            if replay.last_trace == TraceId(1) {
                assert_eq!(replay.state.schema, new);
                assert_eq!(counter(&replay), 2);
            } else {
                assert!(!written);
                assert_eq!(replay.last_trace, TraceId(0));
                assert_eq!(replay.state.schema, schema());
                assert_eq!(counter(&replay), 1);
            }
        },
    );
}

#[test]
fn only_a_checksummed_successor_makes_recovery_refuse_a_damaged_tail() {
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
            b.extend(frame::encode(3, 2, &codec::encode(&v).unwrap()).unwrap());
            fs::write(&p, &b).unwrap();
            assert_eq!(last(&dir), 3);
        } else {
            b[three + 4] ^= 1;
        }
        b[two + 4] ^= 1;
        fs::write(&p, &b).unwrap();
        if reordered {
            corrupt_at(&dir, "log-1", two, 2);
            assert_eq!(fs::read(&p).unwrap(), b);
        } else {
            assert_eq!(last(&dir), 1);
            assert_eq!(fs::read(&p).unwrap(), b[..two]);
        }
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
    oracle::finish_store(&dir, store, &wire, schema(), TraceId(1));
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
    let (mut store, table, wire) = install();
    store
        .startup(1, 0, |flow| {
            for row in &rows {
                table.tx(flow).add(row.clone());
            }
            Ok::<_, ()>(())
        })
        .unwrap();
    oracle::finish_store(&dir, store, &wire, schema(), TraceId(0));

    let (store, table, _) = install();
    store
        .read(2, |flow| {
            let read = table.read(flow);
            let actual: Vec<_> = read.iter().map(|id| read.get(id).unwrap()).collect();
            assert_eq!(actual.len(), rows.len());
            for row in &rows {
                assert!(actual.contains(&row), "missing row: {row:?}");
            }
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
        1,
        &codec::encode(&codec::commit_value(&commit(2), None)).unwrap(),
    )
    .unwrap();
    let mut partial = good.clone();
    partial.extend(&frame[..frame.len() - 1]);
    fs::write(&path, &partial).unwrap();

    let layer = CrashDisk::new(&dir.0, 3, false);
    let mut journal = FileJournal::open(&dir.0, OpenMode::CreateIfMissing, layer.clone()).unwrap();
    assert!(matches!(
        journal.load_state(),
        Err(LoadError::Journal(JournalError::Io {
            operation: "sync data",
            ..
        }))
    ));
    assert_eq!(fs::read(&path).unwrap(), good);
    drop(journal);
    layer.crash(Unsynced::Discard);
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
        .append(2, &new, &commit(2), Some(&snapshot(2)))
        .unwrap();
    journal.sync().unwrap();
    assert!(journal.log_growth().is_none());
    journal.append(3, &new, &commit(3), None).unwrap();
    journal.sync().unwrap();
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
    let loaded = journal.load_state().unwrap().unwrap();
    assert_eq!(loaded.state.schema, new);
    assert_eq!(loaded.state.blocks["Example.Items"].counter, Some(3));
    assert_eq!(loaded.last_trace, commit(3).trace);
    assert_eq!(journal.log_growth().unwrap().since, 3);
}

#[test]
fn an_unregistered_raw_identity_kind_faults_before_append() {
    use engine::{
        Key, Ref, Relations, Single, Store, Table, TableOrder, TableSource, wire::WireCx,
    };
    engine::wire_fields! { #[derive(Clone, PartialEq, Eq)] struct ReviewRef { item: Ref => required("item") } }
    let dir = Directory::new();
    let install = || {
        let mut store = Store::new().unwrap();
        const ITEMS: Key = Key::new("Items");
        const POINTER: Key = Key::new("Ref");
        let relations = Relations::new(&mut store, &[ITEMS, POINTER]);
        let items = Table::<()>::new(
            &mut store,
            relations,
            ITEMS,
            TableOrder::Set,
            TableSource::Owned,
            |_, _, _, _| {},
        )
        .unwrap();
        let pointer = Single::<ReviewRef>::new(&mut store, relations, POINTER, |_, _| {});
        let mut wire = WireCx::default();
        wire.register_origin("Example.Items", items.origin().unwrap())
            .unwrap();
        items.persist(&mut store, "Example.Items");
        pointer.persist(&mut store, "Example.Ref");
        let mut description = schema();
        description.blocks.push(engine::persistence::Block {
            name: "Example.Ref".into(),
            kind: engine::persistence::BlockKind::Singleton { required: false },
            row: engine::persistence::Row {
                fields: vec![engine::persistence::Field {
                    name: "item".into(),
                    optional: false,
                    atom: engine::persistence::Atom::Identity("Example.Items".into()),
                    collection: None,
                    pair: None,
                    stages: vec![],
                }],
                unique: vec![],
            },
        });
        (
            store.open_journal(dir.journal(), &wire, description.clone(), &[]),
            items,
            pointer,
            description,
        )
    };
    let (store, items, pointer, description) = install();
    let mut store = store.unwrap();
    let Err(engine::Failure::Fault(fault)) = store.startup(1, 0, |f| {
        let id = items.tx(f).add(());
        pointer.tx(f).set(ReviewRef { item: id });
        Ok::<_, ()>(())
    }) else {
        panic!("expected an identity kind fault");
    };
    assert!(fault.to_string().contains("Identity is of the wrong kind"));
    assert!(!dir.0.join("log-1").exists());
    assert!(store.stopped().is_none());
    store
        .startup(2, 0, |f| {
            assert!(pointer.get(f).is_none());
            items.tx(f).add(());
            Ok::<_, ()>(())
        })
        .unwrap();
    oracle::finish_store(
        &dir,
        store,
        &engine::wire::WireCx::default(),
        description,
        TraceId(0),
    );
    assert!(install().0.is_ok());
}

#[test]
fn an_unencodable_commit_rolls_back_and_leaves_the_journal_writable() {
    use engine::{
        Failure, Key, Relations, Single, Store,
        persistence::{Block, BlockKind, LoadError},
        wire::{Value, WireCx},
    };
    for existing in [false, true] {
        let dir = Directory::new();
        let install = || {
            let mut store = Store::new().unwrap();
            const ROW: Key = Key::new("Row");
            let relations = Relations::new(&mut store, &[ROW]);
            let row = Single::<Value>::new(&mut store, relations, ROW, |_, _| {});
            row.persist(&mut store, "Example.Row");
            let schema = SchemaDescription {
                blocks: vec![Block {
                    name: "Example.Row".into(),
                    kind: BlockKind::Singleton { required: false },
                    row: Default::default(),
                }],
                ..Default::default()
            };
            (
                store
                    .open_journal(dir.journal(), &WireCx::default(), schema, &[])
                    .unwrap(),
                row,
            )
        };
        let (mut store, row) = install();
        let log = dir.0.join("log-1");
        if existing {
            store.startup(1, 0, |_| Ok::<_, ()>(())).unwrap();
        }
        let before = fs::read(&log).ok();
        let nested = (0..65).fold(Value::Null, |value, _| Value::List(vec![value]));
        let Err(Failure::Fault(fault)) = store.flow(2, 0, |flow| {
            row.tx(flow).set(nested);
            Ok::<_, ()>(())
        }) else {
            panic!("expected an encoding fault");
        };
        assert_eq!(
            fault.persistence_error(),
            Some(&LoadError::Journal(JournalError::Encoding))
        );
        assert!(store.stopped().is_none());
        assert_eq!(fs::read(&log).ok(), before);
        store
            .flow(3, 0, |flow| {
                assert!(row.get(flow).is_none());
                row.tx(flow).set(Value::Bool(true));
                Ok::<_, ()>(())
            })
            .unwrap();
        let trace = TraceId(u64::from(existing));
        oracle::finish_store(
            &dir,
            store,
            &WireCx::default(),
            SchemaDescription {
                blocks: vec![Block {
                    name: "Example.Row".into(),
                    kind: BlockKind::Singleton { required: false },
                    row: Default::default(),
                }],
                ..Default::default()
            },
            trace,
        );
        let (store, row) = install();
        store
            .read(4, |flow| {
                assert_eq!(row.get(flow), Some(&Value::Bool(true)));
                Ok::<_, ()>(())
            })
            .unwrap();
        drop(store);
        assert_eq!(last(&dir), if existing { 2 } else { 1 });
    }
}

#[test]
fn snapshot_age_uses_the_earliest_commit_time_after_a_clock_correction() {
    let dir = Directory::new();
    let day = 86_400_000;
    let mut journal = dir.journal();
    journal.load_state().unwrap();
    for (number, now) in [(1, day * 7), (2, 0)] {
        let mut change = commit(number);
        change.now = now;
        journal.append(number, &schema(), &change, None).unwrap();
        journal.sync().unwrap();
    }
    let live = journal.log_growth().unwrap();
    assert_eq!(live.since, 0);
    assert_eq!(day.saturating_sub(live.since), day);
    drop(journal);

    let mut journal = dir.journal();
    journal.load_state().unwrap();
    let recovered = journal.log_growth().unwrap();
    assert_eq!(recovered.since, live.since);
    assert_eq!(recovered.bytes, live.bytes);
    assert_eq!(day.saturating_sub(recovered.since), day);
}

#[test]
fn metadata_uses_the_exact_integer_encoding() {
    let dir = Directory::new();
    let mut journal = dir.journal();
    journal.load_state().unwrap();
    let mut change = commit(1);
    change.now = u64::MAX;
    change.trace = TraceId(u64::MAX - 1);
    let encoded = codec::encode(&codec::commit_value(&change, None)).unwrap();
    assert!(
        std::str::from_utf8(&encoded)
            .unwrap()
            .contains(r#""time":{"$integer":"18446744073709551615"}"#)
    );
    journal.append(1, &schema(), &change, None).unwrap();
    journal.sync().unwrap();
    drop(journal);
    let mut journal = dir.journal();
    let loaded = journal.load_state().unwrap().unwrap();
    assert_eq!(loaded.last_trace, change.trace);
    assert_eq!(journal.log_growth().unwrap().since, change.now);
    assert_eq!(counter(&loaded), 1);
}

#[test]
fn a_checkpoint_keeps_the_committed_time_after_older_logs_are_pruned() {
    let dir = Directory::new();
    let mut journal = dir.journal();
    assert_eq!(journal.load_state().unwrap(), None);
    journal
        .append(
            1,
            &schema(),
            &ChangeSet {
                now: 900,
                ..commit(1)
            },
            None,
        )
        .unwrap();
    assert_eq!(journal.sync().unwrap(), 1);
    for sequence in 2..=4 {
        append(journal.as_mut(), sequence);
        journal.checkpoint(&snapshot(sequence)).unwrap();
    }
    drop(journal);
    assert!(!dir.0.join("log-1").exists());
    let loaded = dir.journal().load_state().unwrap().unwrap();
    assert_eq!(loaded.last_sequence, 4);
    assert_eq!(loaded.committed_now, 900);
}

#[test]
fn refuses_old_journals_without_changing_them() {
    let header = codec::header_value([0; 16], codec::Kind::Log, &schema());
    let mut header = codec::encode(&header).unwrap();
    let version = b"{\"version\":6";
    assert!(header.starts_with(version));
    header[version.len() - 1] = b'5';
    let v5 = frame::encode(1, 0, &header).unwrap();
    for (bytes, expected) in [
        (
            include_bytes!("../tests/fixtures/v3/log-1").as_slice(),
            "frame checksum mismatch",
        ),
        (
            include_bytes!("../tests/fixtures/v4/log-1").as_slice(),
            "unsupported journal format version",
        ),
        (v5.as_slice(), "unsupported journal format version"),
    ] {
        let dir = Directory::new();
        let path = dir.0.join("log-1");
        fs::write(&path, bytes).unwrap();
        let error = dir.journal().load_state().unwrap_err();
        assert!(
            matches!(
                error,
                LoadError::Journal(JournalError::Corrupt { detail, .. }) if detail == expected
            ),
            "{error}"
        );
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

fn append_named(journal: &mut dyn Journal, sequence: u64, name_length: usize) {
    let mut changes = commit(sequence);
    changes.request = "w".repeat(name_length);
    journal.append(sequence, &schema(), &changes, None).unwrap();
}

#[test]
fn torn_batch_drops_intact_successors_after_payload_or_length_damage() {
    let dir = Directory::new();
    let path = dir.0.join("log-1");
    let mut journal = populated(&dir, 1);
    let durable_len = fs::metadata(&path).unwrap().len() as usize;
    append_named(&mut *journal, 2, PAGE * 2);
    append_named(&mut *journal, 3, 1);
    drop(journal);
    let original = fs::read(&path).unwrap();

    for corrupt_length in [false, true] {
        let mut bytes = original.clone();
        if corrupt_length {
            // A self-consistent corrupted length still must not hide a successor.
            bytes[durable_len + 2] ^= 1;
            bytes[durable_len + 18] ^= 1;
        } else {
            let page = durable_len.div_ceil(PAGE) * PAGE;
            bytes[page..page + PAGE].fill(0);
        }
        fs::write(&path, bytes).unwrap();
        let history =
            recovery::scan(&dir.0, &catalog(&dir.0).unwrap(), recovery::Scan::Log).unwrap();
        assert!(
            history
                .tail
                .unwrap()
                .to_string()
                .contains("dropped sequences 2 through 3")
        );
        let replay = dir.journal().load_state().unwrap().unwrap();
        assert_eq!(replay.last_sequence, 1);
        assert_eq!(fs::metadata(&path).unwrap().len(), durable_len as u64);
    }
}

#[test]
fn checks_every_later_frame_for_proof_that_the_damage_is_synced() {
    let dir = Directory::new();
    let path = dir.0.join("log-1");
    let mut journal = populated(&dir, 1);
    let offset = fs::metadata(&path).unwrap().len() as usize;
    append_named(&mut *journal, 2, 100);
    append_named(&mut *journal, 3, 100);
    assert_eq!(journal.sync().unwrap(), 3);
    append_named(&mut *journal, 4, 100);
    drop(journal);
    let mut bytes = fs::read(&path).unwrap();
    bytes[offset + 2] ^= 1;
    bytes[offset + 18] ^= 1;
    fs::write(&path, &bytes).unwrap();
    corrupt_at(&dir, "log-1", offset, 2);
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn arbitrary_unsynced_page_loss_keeps_a_prefix_with_all_synced_records() {
    for mask in 0..16 {
        let dir = Directory::new();
        drop(populated(&dir, 2));
        let layer = CrashDisk::new(&dir.0, usize::MAX, false);
        let mut journal = FileJournal::open(&dir.0, OpenMode::Existing, layer.clone()).unwrap();
        journal.load_state().unwrap();
        for sequence in 3..=5 {
            append_named(&mut journal, sequence, PAGE - 256);
        }
        drop(journal);
        layer.crash(Unsynced::LostPages(mask));
        let replay = dir.journal().load_state().unwrap().unwrap();
        assert!(
            (2..=5).contains(&replay.last_sequence),
            "lost pages {mask:b}"
        );
        assert_eq!(counter(&replay), replay.last_sequence);
        let history =
            recovery::scan(&dir.0, &catalog(&dir.0).unwrap(), recovery::Scan::Log).unwrap();
        assert_eq!(
            history
                .records
                .iter()
                .map(|record| record.sequence)
                .collect::<Vec<_>>(),
            (1..=replay.last_sequence).collect::<Vec<_>>()
        );
    }
}

#[test]
fn checkpoint_and_schema_rotation_require_a_durability_barrier() {
    let dir = Directory::new();
    let mut journal = populated(&dir, 1);
    append_named(&mut *journal, 2, 1);
    assert_eq!(
        journal.checkpoint(&snapshot(2)),
        Err(JournalError::Unavailable)
    );
    assert!(!dir.0.join("snap-2").exists());
    assert!(!dir.0.join("log-3").exists());
    assert_eq!(journal.sync().unwrap(), 2);
    journal.checkpoint(&snapshot(2)).unwrap();
    assert!(dir.0.join("snap-2").exists());

    append_named(&mut *journal, 3, 1);
    let mut new = schema();
    new.concepts.push(("New".into(), "New".into()));
    assert_eq!(
        journal.append(4, &new, &commit(4), Some(&snapshot(4))),
        Err(JournalError::Unavailable)
    );
    assert!(!dir.0.join("log-4").exists());
    assert!(!dir.0.join(".pending").exists());
}
