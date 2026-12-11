use std::collections::BTreeMap;
use std::sync::{
    Barrier,
    atomic::{AtomicBool, Ordering::Relaxed},
    mpsc,
};

use engine::{
    persistence::{Change, StoredState},
    wire::{Value as StoredValue, Wire, WireCx},
};
use sha2::{Digest, Sha256};

use super::*;

#[path = "crash_server.rs"]
mod observed;
use observed::spawn_observed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Write {
    Task,
    AnotherTask,
    Tag,
    Login,
}

struct Attempt {
    write: Write,
    response: Option<Response>,
    input: Value,
}

impl Write {
    fn request(self, round: usize, index: usize) -> (&'static str, Value) {
        let name = format!("Round {round}, {self:?} {index}");
        match self {
            Self::Task | Self::AnotherTask => ("/api/tasks/add", task_input(name)),
            Self::Tag => ("/api/tags/create", json!({"name": name})),
            Self::Login => ("/api/auth/login", credentials()),
        }
    }
}

impl Attempt {
    fn verify(&self, client: &Client, user: &Value) {
        let Some(response) = &self.response else {
            return;
        };
        match self.write {
            Write::Task | Write::AnotherTask => {
                let task = client
                    .post(
                        "/api/tasks/get",
                        None,
                        json!({"task": response.json["task"]}),
                    )
                    .json;
                assert_eq!(task["title"], self.input["title"]);
                assert_eq!(task["dueAt"], self.input["dueAt"]);
                assert_eq!(task["stage"], "Open");
            }
            Write::Tag => {
                let answer = client.post(
                    "/api/tags/tasks",
                    None,
                    json!({"tag": response.json["tag"]}),
                );
                assert_eq!(answer.json, json!({"tasks": []}));
            }
            Write::Login => {
                let me = client
                    .post("/api/auth/me", Some(&response.cookie()), json!({}))
                    .json;
                assert_eq!(&me["user"], user);
                assert_eq!(&me["user"], &response.json["user"]);
            }
        }
    }
}

fn list_input(anchor: &Value) -> Value {
    json!({"after": anchor["task"], "limit": 32})
}

#[derive(Default)]
struct ReadAnswers(Vec<Response>);

impl ReadAnswers {
    fn observed_unanswered_write(
        &self,
        attempts: &[Attempt],
        recovered: &BTreeMap<String, String>,
    ) -> bool {
        attempts.iter().any(|attempt| {
            let Some(id) = attempt.input["title"]
                .as_str()
                .and_then(|title| recovered.get(title))
            else {
                return false;
            };
            self.0.iter().any(|read| {
                attempt
                    .response
                    .as_ref()
                    .is_none_or(|answer| read.sent < answer.received)
                    && read.json["tasks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|row| row["task"] == *id)
            })
        })
    }

    fn verify(&self, client: &Client, anchor: &Value) -> usize {
        let recovered = client
            .post("/api/tasks/list", None, list_input(anchor))
            .json;
        let rows = recovered["tasks"].as_array().unwrap();
        for read in &self.0 {
            let observed = read.json["tasks"].as_array().unwrap();
            assert_eq!(rows.get(..observed.len()), Some(observed.as_slice()));
        }
        self.0.len()
    }
}

fn read_under_load(
    client: &Client,
    anchor: &Value,
    cookie: &str,
    killing: &AtomicBool,
) -> ReadAnswers {
    let mut reads = ReadAnswers::default();
    let input = list_input(anchor);
    while !killing.load(Relaxed) {
        match client.send("/api/tasks/list", Some(cookie), Some(&input)) {
            Ok(response) => reads.0.push(response.ok()),
            Err(_) if killing.load(Relaxed) => break,
            Err(error) => panic!("list tasks: {error}"),
        }
    }
    reads
}

fn kill_under_load(
    server: &mut Server,
    addr: SocketAddr,
    round: usize,
    jitter: Duration,
    anchor: &Value,
    cookie: &str,
    scratch: &Scratch,
) -> (Vec<Attempt>, ReadAnswers, (usize, usize)) {
    let writes = [Write::Task, Write::AnotherTask, Write::Tag, Write::Login];
    const READERS: usize = 3;
    let ready = Barrier::new(writes.len() + READERS + 1);
    let killing = AtomicBool::new(false);
    let (started, first_acks) = mpsc::channel();
    thread::scope(|scope| {
        let workers = writes.map(|write| {
            let started = started.clone();
            let ready = &ready;
            let killing = &killing;
            scope.spawn(move || {
                ready.wait();
                let client = Client::new(addr);
                let mut attempts = Vec::new();
                for index in 0.. {
                    if killing.load(Relaxed) {
                        break;
                    }
                    let (path, input) = write.request(round, index);
                    let response = match client.send(path, Some(cookie), Some(&input)) {
                        Ok(response) => Some(response.ok()),
                        Err(_) if killing.load(Relaxed) => None,
                        Err(error) => panic!("round {round} {write:?}: {error}"),
                    };
                    let interrupted = response.is_none();
                    attempts.push(Attempt {
                        write,
                        response,
                        input,
                    });
                    if interrupted {
                        break;
                    }
                    if index == 0 {
                        started.send(write).unwrap();
                    }
                    thread::sleep(Duration::from_millis(2));
                }
                attempts
            })
        });
        drop(started);
        let readers: [_; READERS] = std::array::from_fn(|_| {
            scope.spawn(|| {
                ready.wait();
                read_under_load(&Client::new(addr), anchor, cookie, &killing)
            })
        });
        let backup = scope.spawn(|| backup_during_load(scratch, anchor, &killing));
        ready.wait();
        let result: Result<Vec<_>, _> = (0..writes.len())
            .map(|_| first_acks.recv_timeout(TEST_DEADLINE))
            .collect();
        if result.is_ok() {
            thread::sleep(jitter);
        }
        killing.store(true, Relaxed);
        server.kill();
        result.unwrap_or_else(|error| panic!("round {round}: {error}"));
        let attempts = workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect();
        let mut reads = ReadAnswers::default();
        for reader in readers {
            let reader = reader.join().unwrap();
            reads.0.extend(reader.0);
        }
        (attempts, reads, backup.join().unwrap())
    })
}

fn text<'a>(value: &'a StoredValue, field: &str) -> &'a str {
    let StoredValue::String(text) = value.required_field(field).unwrap() else {
        panic!("expected text in {field}");
    };
    text
}

fn cookie_hash(cookie: &str) -> StoredValue {
    let token = cookie.split_once('=').unwrap().1;
    let hash: [u8; 32] = Sha256::digest(token.as_bytes()).into();
    hash.encode(&WireCx::default())
}

fn rows<'a>(
    state: &'a StoredState,
    block: &str,
) -> impl Iterator<Item = (&'a str, &'a StoredValue)> {
    state
        .blocks
        .get(block)
        .into_iter()
        .flat_map(|block| &block.rows)
        .map(|(id, row)| (id.as_str(), row))
}

fn one_row<'a>(
    state: &'a StoredState,
    block: &str,
    matches: impl Fn(&str, &StoredValue) -> bool,
) -> Option<(&'a str, &'a StoredValue)> {
    let mut found = rows(state, block).filter(|(id, row)| matches(id, row));
    let row = found.next();
    assert!(found.next().is_none(), "duplicate effect in {block}");
    row
}

fn journal_files(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let name = entry?.file_name();
        let text = name.to_string_lossy();
        if text.starts_with("log-") || text.starts_with("snap-") {
            files.push(name.into());
        }
    }
    files.sort_unstable();
    Ok(files)
}

fn copy_journal(source: &Path, destination: &Path) -> std::io::Result<bool> {
    let files = journal_files(source)?;
    fs::DirBuilder::new().mode(0o700).create(destination)?;
    for name in &files {
        let to = destination.join(name);
        match fs::copy(source.join(name), &to) {
            Ok(_) => fs::File::open(&to)?.sync_all()?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        }
    }
    fs::File::open(destination)?.sync_all()?;
    Ok(journal_files(source)? == files)
}

fn has_snapshot(files: &[PathBuf]) -> bool {
    files
        .iter()
        .any(|name| name.to_string_lossy().starts_with("snap-"))
}

fn backup_during_load(scratch: &Scratch, anchor: &Value, killing: &AtomicBool) -> (usize, usize) {
    let mut verified = 0;
    let mut with_snapshot = 0;
    let live = scratch.data();
    while !killing.load(Relaxed) && with_snapshot == 0 {
        let copy = Scratch::new("live-backup");
        let data = copy.data();
        let files = journal_files(&live).unwrap();
        if copy_journal(&live, &data).unwrap() {
            let loaded = persistence::open(&data, OpenMode::Existing)
                .unwrap()
                .load_state()
                .unwrap()
                .unwrap();
            assert!(
                loaded.state.blocks["Tasking.Tasks"]
                    .rows
                    .contains_key(anchor["task"].as_str().unwrap())
            );
            let app = tasks::start_with_journal(
                0,
                0,
                |_| Err(engine::EntropyUnavailable),
                Some(persistence::open(&data, OpenMode::Existing).unwrap()),
            )
            .unwrap();
            assert!(app.snapshot().unwrap().state.iter().any(|change| {
                matches!(change, Change::Row { block, id, value: Some(_) } if block == "Tasking.Tasks" && *id == anchor["task"])
            }));
            verified += 1;
            if has_snapshot(&files) && loaded.source.unwrap().sequence > 1 {
                with_snapshot += 1;
            }
        }
        thread::sleep(Duration::from_millis(40));
    }
    (verified, with_snapshot)
}

#[derive(Default)]
struct Counts {
    tasks: usize,
    tags: usize,
    sessions: u64,
}

fn verify_recovered_state(
    scratch: &Scratch,
    counts: &mut Counts,
    attempts: &[Attempt],
    anchor: &Value,
    user: &Value,
    cookie: &str,
) -> BTreeMap<String, String> {
    let copy = Scratch::new("kill-audit");
    assert!(copy_journal(&scratch.data(), &copy.data()).unwrap());
    let loaded = persistence::read_state(copy.data()).unwrap();
    let state = loaded.state;
    let tasks: BTreeMap<_, _> = rows(&state, "Tasking.Tasks")
        .map(|(id, row)| (text(row, "title"), (id, row)))
        .collect();
    let jobs: BTreeMap<_, _> = rows(&state, "Timing.Jobs")
        .map(|(_, row)| (text(row, "subject"), row))
        .collect();
    let anchor = anchor["task"].as_str().unwrap();
    let (_, row) = tasks.values().find(|(id, _)| *id == anchor).unwrap();
    verify_job(row, jobs[anchor]);
    counts.tasks += 1;
    let mut recovered = BTreeMap::new();
    for attempt in attempts {
        let answer = attempt.response.as_ref().map(|response| &response.json);
        match attempt.write {
            Write::Task | Write::AnotherTask => {
                let title = attempt.input["title"].as_str().unwrap();
                if let Some(&(id, row)) = tasks.get(title) {
                    assert_eq!(row.required_field("assignee").unwrap(), &StoredValue::Null);
                    verify_job(row, jobs[id]);
                    if let Some(answer) = answer {
                        assert_eq!(id, answer["task"]);
                    }
                    recovered.insert(title.into(), id.into());
                    counts.tasks += 1;
                } else {
                    assert!(answer.is_none(), "missing acknowledged task");
                }
            }
            Write::Tag => {
                let found = one_row(&state, "Tagging.Tags", |_, row| {
                    text(row, "name") == attempt.input["name"]
                });
                if let Some((id, _)) = found {
                    if let Some(answer) = answer {
                        assert_eq!(id, answer["tag"]);
                    }
                    counts.tags += 1;
                } else {
                    assert!(answer.is_none(), "missing acknowledged tag");
                }
            }
            Write::Login => {}
        }
    }
    assert_eq!(rows(&state, "Tasking.Tasks").count(), counts.tasks);
    assert_eq!(tasks.len(), counts.tasks);
    assert_eq!(rows(&state, "Timing.Jobs").count(), counts.tasks);
    assert_eq!(jobs.len(), counts.tasks);
    if counts.tags != 0 {
        assert_eq!(rows(&state, "Tagging.Tags").count(), counts.tags);
    }

    let initial_hash = cookie_hash(cookie);
    let mut sessions: Vec<_> = rows(&state, "Sessioning.Sessions")
        .map(|(id, row)| (id.rsplit_once('~').unwrap().1.parse::<u64>().unwrap(), row))
        .filter(|(number, row)| {
            *number > counts.sessions && row.required_field("tokenHash").unwrap() != &initial_hash
        })
        .collect();
    sessions.sort_unstable_by_key(|(number, _)| *number);
    let mut sessions = sessions.into_iter();
    for attempt in attempts
        .iter()
        .filter(|attempt| attempt.write == Write::Login)
    {
        if let Some((_, row)) = sessions.next() {
            assert_eq!(text(row, "user"), *user);
            if let Some(response) = &attempt.response {
                assert_eq!(
                    row.required_field("tokenHash").unwrap(),
                    &cookie_hash(&response.cookie())
                );
            }
        } else {
            assert!(attempt.response.is_none(), "missing acknowledged session");
        }
    }
    assert!(sessions.next().is_none(), "extra session");
    counts.sessions = state.blocks["Sessioning.Sessions"].counter.unwrap();
    recovered
}

fn verify_job(task: &StoredValue, job: &StoredValue) {
    assert_eq!(text(job, "topic"), "task reminder");
    assert_eq!(
        task.required_field("dueAt"),
        job.required_field("scheduledFor")
    );
}

fn crash_rounds(rounds: usize, mut random: u64, max_jitter_ms: u64) {
    const MIN_JITTER_MS: u64 = 200;

    let scratch = Scratch::new("kills");
    let mut server = spawn_observed(&scratch, OpenMode::CreateIfMissing);
    let mut client = server.ready(&scratch);
    let user = register(&client);
    let cookie = client.post("/api/auth/login", None, credentials()).cookie();
    let mut checked = Vec::new();
    let mut counts = Counts::default();
    let mut backups = 0;
    let mut checkpoint_backups = 0;
    let mut read_answers = 0;
    let mut reads_saw_writes = false;
    for round in 0..rounds {
        let anchor = client
            .post(
                "/api/tasks/add",
                Some(&cookie),
                task_input(format!("Anchor {round}")),
            )
            .json;

        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let jitter = Duration::from_millis(
            MIN_JITTER_MS + (random >> 32) % (max_jitter_ms - MIN_JITTER_MS + 1),
        );
        let (attempts, reads, (verified, with_snapshot)) = kill_under_load(
            &mut server,
            client.addr,
            round,
            jitter,
            &anchor,
            &cookie,
            &scratch,
        );
        backups += verified;
        checkpoint_backups += with_snapshot;
        assert!(
            attempts
                .iter()
                .filter(|attempt| attempt.response.is_some())
                .count()
                >= 4
        );
        let recovered =
            verify_recovered_state(&scratch, &mut counts, &attempts, &anchor, &user, &cookie);
        server = spawn_observed(&scratch, OpenMode::Existing);
        // Readiness follows startup's full promise check and the pending after runs.
        client = server.ready(&scratch);
        for attempt in &attempts {
            attempt.verify(&client, &user);
        }
        reads_saw_writes |= reads.observed_unanswered_write(&attempts, &recovered);
        read_answers += reads.verify(&client, &anchor);
        checked.push(attempts);
    }
    for attempts in &checked {
        for attempt in attempts {
            attempt.verify(&client, &user);
        }
    }
    let total = checked
        .iter()
        .flatten()
        .filter(|attempt| attempt.response.is_some())
        .count();
    fs::write(scratch.0.join("stop-oracle-server"), []).unwrap();
    assert!(server.wait().success(), "{}", scratch.log());
    let log = scratch.log();
    let verified = log.matches("replay oracle verified sequence").count();
    assert!(verified >= 2, "kill test did not compare rollover states");
    let snapshots = log.matches("snapshot saved at sequence").count();
    assert!(snapshots >= 2, "kill test did not exercise snapshots");
    assert!(
        !scratch.data().join("log-1").exists(),
        "kill test did not exercise pruning"
    );
    assert!(
        checkpoint_backups >= 2,
        "live backups did not exercise retained checkpoints"
    );
    assert!(
        reads_saw_writes,
        "no released read showed a write whose reply was outstanding when the read was sent"
    );
    eprintln!(
        "Verified {total} acknowledged writes and {read_answers} read answers over {rounds} SIGKILLs and {snapshots} snapshots. Restored {backups} live backups, {checkpoint_backups} from checkpoints"
    );
}

#[test]
fn acknowledged_writes_survive_5_kills() {
    crash_rounds(5, 17, 450);
}

#[test]
#[ignore = "30 process kills under concurrent HTTP load"]
fn acknowledged_writes_survive_30_kills() {
    crash_rounds(30, 17, 2_700);
}

#[test]
#[ignore = "300 process kills under concurrent HTTP load"]
fn acknowledged_writes_survive_300_kills() {
    crash_rounds(300, 8191, 2_700);
}
