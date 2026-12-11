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
    Thread,
    Reply,
    Reaction,
    Login,
}

struct Attempt {
    write: Write,
    response: Option<Response>,
    input: Value,
}

impl Write {
    fn request(self, anchor: &Value, round: usize, index: usize) -> (&'static str, Value) {
        let content = format!("Round {round}, {self:?} {index}");
        match self {
            Self::Thread => ("/api/threads/create", json!({ "content": content })),
            Self::Reply => (
                "/api/threads/reply",
                json!({ "parent": anchor["node"], "content": content }),
            ),
            Self::Reaction => (
                "/api/reactions/add",
                json!({ "target": anchor["post"], "kind": format!("kind-{index}") }),
            ),
            Self::Login => ("/api/auth/login", credentials()),
        }
    }
}

impl Attempt {
    fn verify(&self, client: &Client, anchor: &Value, user: &Value) {
        let Some(response) = &self.response else {
            return;
        };
        let answer = &response.json;
        match self.write {
            Write::Thread | Write::Reply => {
                let (conversation, parent) = match self.write {
                    Write::Thread => (&answer["conversation"], &Value::Null),
                    _ => (&anchor["conversation"], &anchor["node"]),
                };
                let thread = client
                    .post(
                        "/api/threads/get",
                        None,
                        json!({ "conversation": conversation }),
                    )
                    .json;
                let nodes = thread["thread"].as_array().unwrap();
                let matching = nodes
                    .iter()
                    .filter(|node| node["post"]["content"] == self.input["content"])
                    .collect::<Vec<_>>();
                assert_eq!(matching.len(), 1, "{answer}");
                let node = matching[0];
                assert_eq!(node["node"], answer["node"]);
                assert_eq!(node["item"], answer["post"]);
                assert_eq!(node["parent"], *parent);
                assert_eq!(node["post"]["author"], *user);
            }
            Write::Reaction => {
                let target = &self.input["target"];
                let reactions = client
                    .post(
                        "/api/reactions/forTarget",
                        None,
                        json!({ "target": target }),
                    )
                    .json;
                let matching: Vec<_> = reactions["reactions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|reaction| reaction["kind"] == self.input["kind"])
                    .collect();
                assert_eq!(
                    matching,
                    [&json!({
                        "reaction": answer["reaction"], "user": user, "kind": self.input["kind"]
                    })]
                );
            }
            Write::Login => {
                let me = client
                    .post("/api/auth/me", Some(&response.cookie()), json!({}))
                    .json;
                assert_eq!(&me["user"], user);
                assert_eq!(&me["user"], &answer["user"]);
            }
        }
    }
}

#[derive(Default)]
struct ReadAnswers {
    threads: Vec<Response>,
    reactions: Vec<Response>,
}

impl ReadAnswers {
    fn observed_unanswered_write(&self, attempts: &[Attempt]) -> bool {
        attempts.iter().any(|attempt| {
            let (reads, field, key) = match attempt.write {
                Write::Reply => (&self.threads, "thread", "content"),
                Write::Reaction => (&self.reactions, "reactions", "kind"),
                _ => return false,
            };
            reads.iter().any(|read| {
                attempt
                    .response
                    .as_ref()
                    .is_none_or(|answer| read.sent < answer.received)
                    && read.json[field].as_array().unwrap().iter().any(|row| {
                        let written = if matches!(attempt.write, Write::Reply) {
                            &row["post"][key]
                        } else {
                            &row[key]
                        };
                        *written == attempt.input[key]
                    })
            })
        })
    }

    fn verify(&self, client: &Client, anchor: &Value) -> usize {
        let recovered_thread = client
            .post(
                "/api/threads/get",
                None,
                json!({ "conversation": anchor["conversation"] }),
            )
            .json;
        let recovered_reactions = client
            .post(
                "/api/reactions/forTarget",
                None,
                json!({ "target": anchor["post"] }),
            )
            .json;
        for answer in &self.threads {
            let nodes = answer.json["thread"].as_array().unwrap();
            let recovered_nodes = recovered_thread["thread"].as_array().unwrap();
            assert_eq!(recovered_nodes.get(..nodes.len()), Some(nodes.as_slice()));
            for context in answer.json["context"].as_array().unwrap() {
                let restored = recovered_thread["context"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["item"] == context["item"])
                    .unwrap();
                assert!(
                    restored["replyCount"].as_u64().unwrap()
                        >= context["replyCount"].as_u64().unwrap()
                );
            }
        }
        for answer in &self.reactions {
            let observed = answer.json["reactions"].as_array().unwrap();
            let recovered = recovered_reactions["reactions"].as_array().unwrap();
            assert!(observed.iter().all(|reaction| recovered.contains(reaction)));
        }
        self.threads.len() + self.reactions.len()
    }
}

fn read_under_load(
    client: &Client,
    anchor: &Value,
    cookie: &str,
    killing: &AtomicBool,
) -> ReadAnswers {
    let mut reads = ReadAnswers::default();
    let thread = json!({ "conversation": anchor["conversation"] });
    let reactions = json!({ "target": anchor["post"] });
    'read: while !killing.load(Relaxed) {
        for (path, input, answers) in [
            ("/api/threads/get", &thread, &mut reads.threads),
            ("/api/reactions/forTarget", &reactions, &mut reads.reactions),
        ] {
            match client.send(path, Some(cookie), Some(input)) {
                Ok(response) => answers.push(response.ok()),
                Err(_) if killing.load(Relaxed) => break 'read,
                Err(error) => panic!("{path}: {error}"),
            }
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
    let writes = [Write::Thread, Write::Reply, Write::Reaction, Write::Login];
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
                    let (path, input) = write.request(anchor, round, index);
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
            reads.threads.extend(reader.threads);
            reads.reactions.extend(reader.reactions);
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
    state.blocks[block]
        .rows
        .iter()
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

fn verify_post(
    state: &StoredState,
    post: (&str, &StoredValue),
    answer: Option<&Value>,
    anchor: Option<&Value>,
    user: &Value,
) {
    let (post_id, post) = post;
    assert_eq!(text(post, "author"), *user);
    let (node_id, node) = one_row(state, "Conversing.Nodes", |_, row| {
        text(row, "item") == post_id
    })
    .unwrap();
    let conversation = text(node, "conversation");
    if let Some(anchor) = anchor {
        assert_eq!(conversation, anchor["conversation"]);
        assert_eq!(text(node, "parent"), anchor["node"]);
    } else {
        let row = &state.blocks["Conversing.Conversations"].rows[conversation];
        assert_eq!(text(row, "root"), node_id);
        assert_eq!(node.required_field("parent").unwrap(), &StoredValue::Null);
    }
    if let Some(answer) = answer {
        assert_eq!(node_id, answer["node"]);
        assert_eq!(post_id, answer["post"]);
        if anchor.is_none() {
            assert_eq!(conversation, answer["conversation"]);
        }
    }
    assert!(
        state.blocks["Formatting.Targets"]
            .rows
            .contains_key(post_id)
    );
    assert!(state.blocks["Linking.Sources"].rows.contains_key(post_id));
    one_row(state, "Revising.Revisions", |_, row| {
        text(row, "item") == post_id
    })
    .unwrap();
    let (_, tracking) = one_row(state, "Tracking.Registrations", |_, row| {
        text(row, "item") == post_id
    })
    .unwrap();
    assert_eq!(text(tracking, "scope"), conversation);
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
                loaded.state.blocks["Posting.Posts"]
                    .rows
                    .contains_key(anchor["post"].as_str().unwrap())
            );
            let app = forum::start_with_journal(
                forum::Computing::new("http://localhost:8080".into(), None),
                0,
                0,
                |_| Err(engine::EntropyUnavailable),
                Some(persistence::open(&data, OpenMode::Existing).unwrap()),
            )
            .unwrap();
            assert!(app.snapshot().unwrap().state.iter().any(|change| {
                matches!(change, Change::Row { block, id, value: Some(_) } if block == "Posting.Posts" && *id == anchor["post"])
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
    posts: usize,
    threads: usize,
    reactions: usize,
    sessions: u64,
}

fn verify_recovered_state(
    scratch: &Scratch,
    counts: &mut Counts,
    attempts: &[Attempt],
    anchor: &Value,
    user: &Value,
    cookie: &str,
) {
    let copy = Scratch::new("kill-audit");
    assert!(copy_journal(&scratch.data(), &copy.data()).unwrap());
    let mut journal = persistence::open(copy.data(), OpenMode::Existing).unwrap();
    let state = journal.load_state().unwrap().unwrap().state;

    let post_id = anchor["post"].as_str().unwrap();
    let post = &state.blocks["Posting.Posts"].rows[post_id];
    verify_post(&state, (post_id, post), Some(anchor), None, user);
    counts.posts += 1;
    counts.threads += 1;
    for attempt in attempts {
        let answer = attempt.response.as_ref().map(|response| &response.json);
        match attempt.write {
            Write::Thread | Write::Reply => {
                let found = one_row(&state, "Posting.Posts", |_, row| {
                    text(row, "content") == attempt.input["content"]
                });
                if let Some(post) = found {
                    let parent = (attempt.write == Write::Reply).then_some(anchor);
                    verify_post(&state, post, answer, parent, user);
                    counts.posts += 1;
                    counts.threads += usize::from(attempt.write == Write::Thread);
                } else {
                    assert!(answer.is_none(), "missing acknowledged post");
                }
            }
            Write::Reaction => {
                let found = one_row(&state, "Reacting.Reactions", |_, row| {
                    text(row, "target") == anchor["post"]
                        && text(row, "kind") == attempt.input["kind"]
                });
                if let Some((id, row)) = found {
                    assert_eq!(text(row, "reactor"), *user);
                    if let Some(answer) = answer {
                        assert_eq!(id, answer["reaction"]);
                    }
                    counts.reactions += 1;
                } else {
                    assert!(answer.is_none(), "missing acknowledged reaction");
                }
            }
            Write::Login => {}
        }
    }
    for block in [
        "Posting.Posts",
        "Conversing.Nodes",
        "Formatting.Targets",
        "Linking.Sources",
        "Revising.Revisions",
        "Tracking.Registrations",
    ] {
        assert_eq!(rows(&state, block).count(), counts.posts, "{block}");
    }
    assert_eq!(
        rows(&state, "Conversing.Conversations").count(),
        counts.threads
    );
    assert_eq!(rows(&state, "Reacting.Reactions").count(), counts.reactions);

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
}

fn crash_rounds(rounds: usize, mut random: u64, max_jitter_ms: u64) {
    const MIN_JITTER_MS: u64 = 200;

    let scratch = Scratch::new("kills");
    let mut server = spawn_observed(&scratch, Some(&setup_verifier()), OpenMode::CreateIfMissing);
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
                "/api/threads/create",
                Some(&cookie),
                json!({ "content": format!("Anchor {round}") }),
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
        verify_recovered_state(&scratch, &mut counts, &attempts, &anchor, &user, &cookie);
        server = spawn_observed(&scratch, None, OpenMode::Existing);
        // Readiness follows startup's full promise check and the pending after runs.
        client = server.ready(&scratch);
        for attempt in &attempts {
            attempt.verify(&client, &anchor, &user);
        }
        reads_saw_writes |= reads.observed_unanswered_write(&attempts);
        read_answers += reads.verify(&client, &anchor);
        checked.push((anchor, attempts));
    }
    for (anchor, attempts) in &checked {
        for attempt in attempts {
            attempt.verify(&client, anchor, &user);
        }
    }
    let total = checked
        .iter()
        .flat_map(|(_, attempts)| attempts)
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
