use std::{
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use super::*;
use oracle::View::{Prefix, Snapshot as Saved};

const DEADLINE: Duration = Duration::from_secs(10);

pub(super) fn await_condition(mut test: impl FnMut() -> bool) {
    let deadline = Instant::now() + DEADLINE;
    while !test() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
}

fn start<L: FileLayer + Clone + Send + 'static>(
    directory: &Path,
    layer: L,
    rebuild: impl Fn(LoadedState) -> Result<Snapshot, LoadError> + Send + 'static,
) -> FileJournal<L> {
    let mut journal =
        FileJournal::open(directory, OpenMode::CreateIfMissing, layer.clone()).unwrap();
    journal.load_state().unwrap();
    journal.snapshots =
        Some(snapshots::Schedule::start(directory, layer, 1, Box::new(rebuild)).unwrap());
    journal
}

fn rebuild(loaded: LoadedState) -> Result<Snapshot, LoadError> {
    assert_eq!(loaded.last_sequence, counter(&loaded));
    Ok(snapshot(loaded.last_sequence))
}

#[test]
fn a_blocked_checkpointer_never_waits_on_or_opens_the_active_segment() {
    let dir = Directory::new();
    let (building, builds) = mpsc::channel();
    let (unblock, blocked) = mpsc::channel();
    let mut journal = start(&dir.0, Disk, move |loaded| {
        building.send(loaded.last_sequence).unwrap();
        if loaded.last_sequence == 1 {
            blocked.recv_timeout(DEADLINE).unwrap();
        }
        rebuild(loaded)
    });
    append(&mut journal, 1);
    journal.maintain(1).unwrap();
    oracle::rollover(&journal, 1, &snapshot(1), Prefix);
    await_condition(|| {
        journal.maintain(1).unwrap();
        builds.try_recv().is_ok_and(|sequence| sequence == 1)
    });
    for sequence in 2..=4 {
        append(&mut journal, sequence);
        journal.maintain(sequence).unwrap();
        assert!(dir.0.join(format!("log-{}", sequence + 1)).is_file());
        oracle::rollover(&journal, sequence, &snapshot(sequence), Prefix);
    }
    append(&mut journal, 5);
    // The active segment is unreadable to recovery after this replacement.
    let other = Directory::new();
    drop(populated(&other, 1));
    fs::copy(other.0.join("log-1"), dir.0.join("log-5")).unwrap();
    unblock.send(()).unwrap();
    await_condition(|| {
        journal.snapshots.as_mut().unwrap().check(5).unwrap();
        match builds.try_recv() {
            Ok(sequence) => {
                assert_eq!(sequence, 4);
                true
            }
            Err(_) => false,
        }
    });
    await_condition(|| dir.0.join("snap-4").exists());
    oracle::rollover(&journal, 1, &snapshot(1), Saved);
    oracle::rollover(&journal, 4, &snapshot(4), Saved);
    assert!(!dir.0.join("snap-2").exists());
    assert!(!dir.0.join("snap-3").exists());
}

#[test]
fn closed_segment_damage_requests_one_live_repair() {
    let dir = Directory::new();
    let mut journal = start(&dir.0, Disk, rebuild);
    append(&mut journal, 1);
    let log = dir.0.join("log-1");
    let mut bytes = fs::read(&log).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&log, bytes).unwrap();
    journal.maintain(1).unwrap();
    append(&mut journal, 2);
    assert!(matches!(
        journal.finish().unwrap(),
        engine::persistence::JournalMaintenance::RepairSnapshot
    ));
    journal.checkpoint(&snapshot(2)).unwrap();
    assert!(!log.exists());
    assert!(dir.0.join("snap-2").exists());
    oracle::rollover(&journal, 2, &snapshot(2), Saved);
    drop(journal);
    assert_eq!(last_sequence(&dir), 2);
}

fn last_sequence(dir: &Directory) -> u64 {
    read_state(&dir.0).unwrap().last_sequence
}

#[test]
fn a_promise_failure_keeps_recoverys_message() {
    let dir = Directory::new();
    let expected = LoadError::Promises(Vec::new());
    let fault = expected.clone();
    let mut journal = start(&dir.0, Disk, move |_| Err(fault.clone()));
    append(&mut journal, 1);
    journal.maintain(1).unwrap();
    await_condition(|| journal.snapshots.as_mut().unwrap().check(1).is_err());
    assert!(matches!(journal.maintain(1), Err(error) if error == expected));
    assert!(!dir.0.join("snap-1").exists());
}

#[test]
fn a_failed_snapshot_write_keeps_the_log_until_the_next_rollover() {
    let dir = Directory::new();
    let (failed, failure) = mpsc::sync_channel(1);
    let mut journal = start(&dir.0, TestDisk::new(StopAt::Fail(failed)), rebuild);
    append(&mut journal, 1);
    journal.maintain(1).unwrap();
    oracle::rollover(&journal, 1, &snapshot(1), Prefix);
    await_condition(|| {
        journal.maintain(1).unwrap();
        failure.try_recv().is_ok()
    });
    assert!(!dir.0.join("snap-1").exists());
    assert!(dir.0.join("log-1").exists());
    append(&mut journal, 2);
    journal.maintain(2).unwrap();
    oracle::rollover(&journal, 2, &snapshot(2), Prefix);
    await_condition(|| {
        journal.maintain(2).unwrap();
        dir.0.join("snap-2").exists()
    });
    oracle::rollover(&journal, 2, &snapshot(2), Saved);
    drop(journal);
    assert_eq!(last_sequence(&dir), 2);
}

struct Pause {
    ready: PathBuf,
    phase: String,
}

impl Pause {
    fn at(&self, phase: &str) {
        if self.phase == phase {
            fs::write(&self.ready, []).unwrap();
            loop {
                thread::park();
            }
        }
    }
}

enum StopAt {
    Kill(Pause),
    Fail(mpsc::SyncSender<()>),
}

#[derive(Clone)]
struct TestDisk {
    stop: Arc<StopAt>,
    writes: Arc<AtomicUsize>,
}

impl TestDisk {
    fn new(stop: StopAt) -> Self {
        Self {
            stop: Arc::new(stop),
            writes: Arc::default(),
        }
    }
}

impl FileLayer for TestDisk {
    fn write(&self, file: &mut File, bytes: &[u8]) -> io::Result<()> {
        if thread::current().name() == Some("checkpointer") {
            let writes = self.writes.fetch_add(1, Ordering::Relaxed);
            match &*self.stop {
                StopAt::Kill(pause) if writes == 1 && pause.phase == "staging" => {
                    Disk.write(file, &bytes[..bytes.len() / 2])?;
                    pause.at("staging");
                }
                StopAt::Fail(failed) if writes == 1 => {
                    failed.send(()).unwrap();
                    return Err(io::Error::other("snapshot disk full"));
                }
                _ => {}
            }
        }
        Disk.write(file, bytes)
    }

    fn sync_data(&self, file: &File) -> io::Result<()> {
        Disk.sync_data(file)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if from.ends_with(".snapshot-pending")
            && let StopAt::Kill(pause) = &*self.stop
        {
            pause.at("before rename");
            Disk.rename(from, to)?;
            pause.at("after rename");
            return Ok(());
        }
        Disk.rename(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        Disk.remove(path)?;
        if path.ends_with("snap-1")
            && let StopAt::Kill(pause) = &*self.stop
        {
            pause.at("retention");
        }
        Ok(())
    }

    fn sync_directory(&self, directory: &Path) -> io::Result<()> {
        Disk.sync_directory(directory)
    }
}

#[test]
fn kill_during_each_background_checkpoint_phase_preserves_acknowledged_commits() {
    for phase in [
        "load",
        "staging",
        "before rename",
        "after rename",
        "retention",
    ] {
        let scratch = Directory::new();
        let directory = scratch.0.join("store");
        let mut journal = open(&directory, OpenMode::CreateIfMissing).unwrap();
        journal.load_state().unwrap();
        for sequence in 1..=2 {
            append(&mut *journal, sequence);
            journal.checkpoint(&snapshot(sequence)).unwrap();
        }
        append(&mut *journal, 3);
        drop(journal);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::background::checkpoint_child"])
            .env("CHECKPOINT_TEST_DIR", &scratch.0)
            .env("CHECKPOINT_TEST_PHASE", phase)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + DEADLINE;
        while !(scratch.0.join("paused").exists() && scratch.0.join("acknowledged").exists()) {
            if Instant::now() >= deadline || child.try_wait().unwrap().is_some() {
                let _ = child.kill();
                let _ = child.wait();
                panic!("child failed to reach {phase}");
            }
            thread::sleep(Duration::from_millis(2));
        }
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
        let recovered = read_state(&directory).unwrap();
        assert_eq!(recovered.last_sequence, 4, "{phase}");
        assert_eq!(counter(&recovered), 4, "{phase}");
    }
}

#[test]
fn checkpoint_child() {
    let Some(scratch) = std::env::var_os("CHECKPOINT_TEST_DIR").map(PathBuf::from) else {
        return;
    };
    let phase = std::env::var("CHECKPOINT_TEST_PHASE").unwrap();
    let pause = Pause {
        ready: scratch.join("paused"),
        phase: phase.clone(),
    };
    let mut journal = start(
        &scratch.join("store"),
        TestDisk::new(StopAt::Kill(pause)),
        {
            let ready = scratch.join("paused");
            move |loaded| {
                Pause {
                    ready: ready.clone(),
                    phase: phase.clone(),
                }
                .at("load");
                rebuild(loaded)
            }
        },
    );
    journal.maintain(3).unwrap();
    oracle::rollover(&journal, 3, &snapshot(3), Prefix);
    append(&mut journal, 4);
    fs::write(scratch.join("acknowledged"), []).unwrap();
    loop {
        journal.snapshots.as_mut().unwrap().check(4).unwrap();
        thread::park_timeout(Duration::from_millis(2));
    }
}

#[test]
fn encoding_failure_waits_for_an_explicit_request() {
    let dir = Directory::new();
    let (built, builds) = mpsc::channel();
    let mut journal = start(&dir.0, Disk, move |loaded| {
        let sequence = loaded.last_sequence;
        built.send(sequence).unwrap();
        if sequence == 1 {
            use engine::wire::Value;
            let nested = (0..70).fold(Value::Null, |value, _| Value::List(vec![value]));
            return Ok(Snapshot {
                state: vec![Change::Singleton {
                    block: "Too.Deep".into(),
                    value: Some(nested),
                }],
            });
        }
        rebuild(loaded)
    });
    append(&mut journal, 1);
    await_condition(|| {
        journal.maintain(1).unwrap();
        builds.try_recv().is_ok_and(|sequence| sequence == 1)
    });
    await_condition(|| journal.snapshots.as_ref().unwrap().encoding_suspended());
    oracle::rollover(&journal, 1, &snapshot(1), Prefix);
    for sequence in 2..=4 {
        append(&mut journal, sequence);
        journal.maintain(sequence).unwrap();
        assert!(journal.snapshots.as_ref().unwrap().encoding_suspended());
        assert!(dir.0.join(format!("log-{}", sequence + 1)).is_file());
        oracle::rollover(&journal, sequence, &snapshot(sequence), Prefix);
    }
    assert!(builds.try_recv().is_err());
    assert!(dir.0.join("log-1").is_file());

    assert!(journal.request_checkpoint().unwrap() == CheckpointRequest::Queued);
    journal.finish().unwrap();
    assert_eq!(builds.try_recv().unwrap(), 4);
    assert!(dir.0.join("snap-4").is_file());
    oracle::rollover(&journal, 4, &snapshot(4), Saved);
    drop(journal);
    assert_eq!(last_sequence(&dir), 4);
}
