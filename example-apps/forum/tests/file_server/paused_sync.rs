use std::sync::{Barrier, mpsc};

use engine::persistence::{
    ChangeSet, Journal, JournalError, LoadError, LoadedState, SchemaDescription, Snapshot,
};
use transport_http::{Settings, serve};

use super::*;

// Hold the append in memory so SIGKILL reliably loses the unsynced write.
struct PausedJournal {
    file: Box<dyn Journal>,
    marker: PathBuf,
    pending: bool,
    durable: bool,
}

impl Journal for PausedJournal {
    fn store_id(&self) -> Result<[u8; 16], JournalError> {
        self.file.store_id()
    }

    fn migration(
        &mut self,
    ) -> Result<&mut dyn engine::persistence::MigrationJournal, JournalError> {
        self.file.migration()
    }

    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
        self.file.load_state()
    }

    fn append(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), JournalError> {
        if commit.request == "replyToThread" {
            self.pending = true;
            if self.durable {
                self.file.append(sequence, schema, commit, checkpoint)?;
            }
            Ok(())
        } else {
            self.file.append(sequence, schema, commit, checkpoint)
        }
    }

    fn sync(&mut self) -> Result<u64, JournalError> {
        if self.pending {
            if self.durable {
                self.file.sync()?;
            }
            fs::write(&self.marker, []).unwrap();
            loop {
                thread::park();
            }
        }
        self.file.sync()
    }

    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        self.file.checkpoint(snapshot)
    }
}

#[test]
#[ignore = "subprocess of reads_survive_a_kill_during_sync"]
fn serve_with_paused_sync() {
    let Some(directory) = std::env::var_os("FORUM_PAUSED_SYNC_TEST").map(PathBuf::from) else {
        return;
    };
    let durable = std::env::var_os("FORUM_PAUSED_SYNC_DURABLE").is_some();
    let file = persistence::open(directory.join("store"), OpenMode::Existing).unwrap();
    serve(
        move |now, seed, entropy| {
            forum::start_with_journal(
                forum::Computing::new("http://localhost:8080".into(), None),
                now,
                seed,
                entropy,
                Some(Box::new(PausedJournal {
                    file,
                    marker: directory.join("syncing"),
                    pending: false,
                    durable,
                })),
            )
        },
        forum::http(),
        Settings {
            bind: ([127, 0, 0, 1], 0).into(),
            test_only: forum::drivers::addresses().collect(),
            reader_threads: 3,
            on_listening: Box::new(|address, _| println!("Forum listening on {address}")),
            ..Settings::default()
        },
        std::future::pending(),
    )
    .unwrap();
}

#[test]
fn reads_survive_a_kill_during_sync() {
    let scratch = Scratch::new("paused-sync");
    let mut seed = Server::spawn(
        &scratch,
        u64::MAX,
        Some(&setup_verifier()),
        OpenMode::CreateIfMissing,
    );
    let client = seed.ready(&scratch);
    register(&client);
    let cookie = client.post("/api/auth/login", None, credentials()).cookie();
    let anchor = client
        .post(
            "/api/threads/create",
            Some(&cookie),
            json!({"content": "Anchor"}),
        )
        .json;
    seed.kill();

    let mut server = paused_server(&scratch, false);
    let client = server.ready(&scratch);
    let input = json!({"conversation": anchor["conversation"]});
    let escaped = thread::scope(|scope| {
        let writer = scope.spawn(|| {
            Client::new(client.addr)
                .send(
                    "/api/threads/reply",
                    Some(&cookie),
                    Some(&json!({"parent": anchor["node"], "content": "Unsynced"})),
                )
                .is_ok()
        });
        let deadline = Instant::now() + TEST_DEADLINE;
        while !scratch.0.join("syncing").exists() {
            assert!(Instant::now() < deadline, "writer did not pause in sync");
            thread::sleep(Duration::from_millis(5));
        }
        let ready = Barrier::new(4);
        let (answered, answers) = mpsc::channel();
        let addr = client.addr;
        let (ready, input) = (&ready, &input);
        let escaped = thread::scope(|readers| {
            for _ in 0..3 {
                let answered = answered.clone();
                readers.spawn(move || {
                    let client = Client::new(addr);
                    ready.wait();
                    if let Ok(response) = client.send("/api/threads/get", None, Some(input)) {
                        answered.send(response.ok().json).unwrap();
                    }
                });
            }
            ready.wait();
            let first = answers.recv_timeout(Duration::from_millis(500)).ok();
            server.kill();
            drop(answered);
            first.into_iter().chain(answers).collect::<Vec<_>>()
        });
        assert!(
            !writer.join().unwrap(),
            "write answered while sync was paused"
        );
        escaped
    });
    let mut restarted = Server::spawn(&scratch, u64::MAX, None, OpenMode::Existing);
    let recovered = restarted
        .ready(&scratch)
        .post("/api/threads/get", None, input)
        .json;
    assert_eq!(recovered["thread"].as_array().unwrap().len(), 1);
    for released in escaped {
        assert_eq!(
            released, recovered,
            "released read exposed a write lost after SIGKILL"
        );
    }
}

pub(super) fn paused_server(scratch: &Scratch, durable: bool) -> Server {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--ignored",
            "--exact",
            "paused_sync::serve_with_paused_sync",
            "--nocapture",
        ])
        .env("FORUM_PAUSED_SYNC_TEST", &scratch.0)
        .stdout(fs::File::create(scratch.0.join("listening")).unwrap())
        .stderr(fs::File::create(scratch.0.join("server.log")).unwrap());
    if durable {
        command.env("FORUM_PAUSED_SYNC_DURABLE", "1");
    }
    Server {
        child: command.spawn().unwrap(),
    }
}
