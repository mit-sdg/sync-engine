use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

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
    let held = persistence::open(&dir.0).unwrap();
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
    assert!(persistence::open(&dir.0).is_ok());
}

#[test]
fn lock_child() {
    if let Some(directory) = std::env::var_os("PERSISTENCE_TEST_LOCK") {
        assert!(matches!(
            persistence::open(Path::new(&directory)),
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
    let mut journal = persistence::open(&source.0).unwrap();
    assert_eq!(journal.load().unwrap(), None);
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
            && warning.contains("damaged final record")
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
    let mut journal = persistence::open(&backup.0).unwrap();
    let replay = journal.load().unwrap().unwrap();
    assert_eq!(replay.last_trace, TraceId(1));
    assert_eq!(replay.changes.len(), 1);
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
