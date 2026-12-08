use std::sync::{
    Barrier,
    atomic::{AtomicBool, Ordering::Relaxed},
    mpsc,
};

use engine::{
    persistence::{Change, ChangeSet},
    wire::Value as StoredValue,
};

use super::*;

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

    fn name(self) -> &'static str {
        match self {
            Self::Thread => "createThread",
            Self::Reply => "replyToThread",
            Self::Reaction => "addReaction",
            Self::Login => "login",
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

fn kill_under_load(
    server: &mut Server,
    addr: SocketAddr,
    round: usize,
    jitter: Duration,
    anchor: &Value,
    cookie: &str,
) -> Vec<Attempt> {
    let writes = [Write::Thread, Write::Reply, Write::Reaction, Write::Login];
    let ready = Barrier::new(writes.len() + 1);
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
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    })
}

fn row<'a>(commit: &'a ChangeSet, block: &str) -> (&'a str, &'a StoredValue) {
    let mut rows = commit.changes.iter().filter_map(|change| match change {
        Change::Row {
            block: name,
            id,
            value,
        } if name == block => Some((id.as_str(), value.as_ref().unwrap())),
        _ => None,
    });
    let row = rows
        .next()
        .unwrap_or_else(|| panic!("{} omitted {block}", commit.request));
    assert!(
        rows.next().is_none(),
        "{} wrote duplicate {block} rows",
        commit.request
    );
    row
}

fn text<'a>(value: &'a StoredValue, field: &str) -> &'a str {
    let StoredValue::String(text) = value.required_field(field).unwrap() else {
        panic!("expected text in {field}");
    };
    text
}

fn verify_thread(write: Write, commit: &ChangeSet, input: &Value, anchor: &Value, user: &Value) {
    let (post_id, post) = row(commit, "Posting.Posts");
    assert_eq!(text(post, "content"), input["content"]);
    assert_eq!(text(post, "author"), *user);
    let (node_id, node) = row(commit, "Conversing.Nodes");
    assert_eq!(text(node, "item"), post_id);
    let conversation_id = if write == Write::Thread {
        let (id, conversation) = row(commit, "Conversing.Conversations");
        assert_eq!(text(conversation, "root"), node_id);
        assert_eq!(node.required_field("parent").unwrap(), &StoredValue::Null);
        id
    } else {
        assert!(!commit.changes.iter().any(|change| matches!(
            change, Change::Row { block, .. } if block == "Conversing.Conversations"
        )));
        assert_eq!(text(node, "parent"), anchor["node"]);
        anchor["conversation"].as_str().unwrap()
    };
    assert_eq!(text(node, "conversation"), conversation_id);
    assert_eq!(row(commit, "Formatting.Targets").0, post_id);
    assert_eq!(text(row(commit, "Linking.LinkLists").1, "source"), post_id);
    assert_eq!(text(row(commit, "Revising.Revisions").1, "item"), post_id);
    let (_, tracking) = row(commit, "Tracking.Registrations");
    assert_eq!(text(tracking, "item"), post_id);
    assert_eq!(text(tracking, "scope"), conversation_id);
}

fn verify_commits(
    scratch: &Scratch,
    previous: &mut usize,
    round: usize,
    attempts: &[Attempt],
    anchor: &Value,
    user: &Value,
) {
    let copy = Scratch::new("kill-audit");
    fs::create_dir(copy.data()).unwrap();
    for file in fs::read_dir(scratch.data()).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), copy.data().join(file.file_name())).unwrap();
    }
    let replay = persistence::open(copy.data())
        .unwrap()
        .load()
        .unwrap()
        .unwrap();
    assert!(replay.snapshot.is_none());
    let commits = &replay.changes[*previous..];
    *previous = replay.changes.len();
    for write in [Write::Thread, Write::Reply, Write::Reaction, Write::Login] {
        let mut commits = commits
            .iter()
            .filter(|commit| commit.request == write.name());
        if write == Write::Thread {
            verify_thread(
                write,
                commits.next().unwrap(),
                &json!({"content": format!("Anchor {round}")}),
                anchor,
                user,
            );
        }
        if round == 0 && write == Write::Login {
            row(commits.next().unwrap(), "Sessioning.Sessions");
        }
        for attempt in attempts.iter().filter(|attempt| attempt.write == write) {
            let Some(commit) = commits.next() else {
                assert!(attempt.response.is_none(), "missing acknowledged {write:?}");
                continue;
            };
            match write {
                Write::Thread | Write::Reply => {
                    verify_thread(write, commit, &attempt.input, anchor, user)
                }
                Write::Reaction => {
                    let (_, reaction) = row(commit, "Reacting.Reactions");
                    assert_eq!(text(reaction, "kind"), attempt.input["kind"]);
                    assert_eq!(text(reaction, "target"), attempt.input["target"]);
                    assert_eq!(text(reaction, "reactor"), *user);
                }
                Write::Login => {
                    let (_, session) = row(commit, "Sessioning.Sessions");
                    assert_eq!(text(session, "user"), *user);
                    if let Some(response) = &attempt.response {
                        assert_eq!(
                            text(session, "token"),
                            response.cookie().split_once('=').unwrap().1
                        );
                    }
                }
            }
        }
        assert!(
            commits.next().is_none(),
            "extra {write:?} commit in round {round}"
        );
    }
}

fn crash_rounds(rounds: usize, mut random: u64) {
    let scratch = Scratch::new("kills");
    // Keep the request records across rounds so each attempt can be checked.
    let mut server = Server::spawn(&scratch, u64::MAX, Some(&setup_verifier()));
    let mut client = server.ready(&scratch);
    let user = register(&client);
    let cookie = client.post("/api/auth/login", None, credentials()).cookie();
    let mut checked = Vec::new();
    let mut previous = 0;
    for round in 0..rounds {
        let anchor = client
            .post(
                "/api/threads/create",
                Some(&cookie),
                json!({ "content": format!("Anchor {round}") }),
            )
            .json;

        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let jitter = Duration::from_micros(1_000 + (random >> 32) % 80_000);
        let attempts = kill_under_load(&mut server, client.addr, round, jitter, &anchor, &cookie);
        assert!(
            attempts
                .iter()
                .filter(|attempt| attempt.response.is_some())
                .count()
                >= 4
        );
        verify_commits(&scratch, &mut previous, round, &attempts, &anchor, &user);
        server = Server::spawn(&scratch, u64::MAX, None);
        // Readiness follows startup's full promise check and the pending after runs.
        client = server.ready(&scratch);
        for attempt in &attempts {
            attempt.verify(&client, &anchor, &user);
        }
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
    eprintln!("Verified {total} acknowledged writes over {rounds} SIGKILLs");
}

#[test]
fn acknowledged_writes_survive_30_kills() {
    crash_rounds(30, 17);
}

#[test]
#[ignore = "300 process kills under concurrent HTTP load"]
fn acknowledged_writes_survive_300_kills() {
    crash_rounds(300, 8191);
}
