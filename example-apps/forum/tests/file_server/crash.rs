use std::sync::{
    Barrier,
    atomic::{AtomicBool, Ordering::Relaxed},
    mpsc,
};

use super::*;

#[derive(Clone, Copy, Debug)]
enum Write {
    Thread,
    Reply,
    Reaction,
    Login,
}

struct Ack {
    write: Write,
    response: Response,
    input: Value,
}

impl Write {
    fn request(self, anchor: &Value, round: usize, index: usize) -> (&'static str, Value) {
        let content = format!("Round {round}, write {index}");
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

impl Ack {
    fn verify(&self, client: &Client, anchor: &Value, user: &Value) {
        let answer = &self.response.json;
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
                assert!(
                    thread["thread"].as_array().unwrap().iter().any(|node| {
                        node["node"] == answer["node"]
                            && node["item"] == answer["post"]
                            && node["parent"] == *parent
                            && node["post"]["content"] == self.input["content"]
                            && node["post"]["author"] == *user
                    }),
                    "missing acknowledged {:?}: {answer} ({})",
                    self.write,
                    self.input
                );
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
                assert!(
                    reactions["reactions"].as_array().unwrap().contains(&json!({
                        "reaction": answer["reaction"], "user": user, "kind": self.input["kind"]
                    })),
                    "missing acknowledged reaction {answer} ({})",
                    self.input
                );
            }
            Write::Login => {
                let me = client
                    .post("/api/auth/me", Some(&self.response.cookie()), json!({}))
                    .json;
                assert_eq!(&me["user"], user);
                assert_eq!(&me["user"], &answer["user"]);
            }
        }
    }
}

fn kill_under_load(
    server: &mut Server,
    round: usize,
    jitter: Duration,
    anchor: &Value,
    cookie: &str,
) -> Vec<Ack> {
    let addr = server.addr;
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
                let mut acks = Vec::new();
                for index in 0.. {
                    if killing.load(Relaxed) {
                        break;
                    }
                    let (path, input) = write.request(anchor, round, index);
                    let response = match client.send(path, Some(cookie), Some(&input)) {
                        Ok(response) => response.ok(),
                        Err(_) if killing.load(Relaxed) => break,
                        Err(error) => panic!("round {round} {write:?}: {error}"),
                    };
                    acks.push(Ack {
                        write,
                        response,
                        input,
                    });
                    if index == 0 {
                        started.send(write).unwrap();
                    }
                }
                acks
            })
        });
        drop(started);
        ready.wait();
        let result: Result<Vec<_>, _> = (0..writes.len())
            .map(|_| first_acks.recv_timeout(Duration::from_secs(15)))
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

fn crash_rounds(rounds: usize, mut random: u64) {
    let scratch = Scratch::new("kills");
    let mut server = Server::spawn(&scratch, 32_000, Some(&setup_verifier()));
    let mut client = server.ready(&scratch);
    let user = register(&client);
    let cookie = client.post("/api/auth/login", None, credentials()).cookie();
    let mut checked = Vec::new();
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
        let acks = kill_under_load(&mut server, round, jitter, &anchor, &cookie);
        assert!(acks.len() >= 4, "round {round}");
        server = Server::spawn(&scratch, 32_000, None);
        // Readiness follows startup's full promise check and the pending after runs.
        client = server.ready(&scratch);
        for ack in &acks {
            ack.verify(&client, &anchor, &user);
        }
        checked.push((anchor, acks));
    }
    for (anchor, acks) in &checked {
        for ack in acks {
            ack.verify(&client, anchor, &user);
        }
    }
    let total: usize = checked.iter().map(|(_, acks)| acks.len()).sum();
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
