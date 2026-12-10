use std::sync::{Arc, Mutex, mpsc};

use engine::{
    TraceId,
    persistence::{
        Change, ChangeSet, Journal, JournalError, LoadError, LoadedState, SchemaDescription,
        Snapshot,
    },
    wire::{Value as WireValue, Wire, WireCx},
};
use forum::{Computing, authenticating::values::PasswordVerifier};
use tokio::sync::oneshot;
use transport_http::{Settings, serve};

use super::*;

const RECORDS: usize = 1_000_000;
const STARTUP_BUDGET: Duration = Duration::from_secs(5);

#[test]
#[ignore = "writes one million change sets; run in release mode"]
fn release_scale() {
    let scratch = Scratch::new("scale");
    let verifier = setup_verifier();
    let mut seed = Server::spawn(
        &scratch,
        u64::MAX,
        Some(&verifier),
        OpenMode::CreateIfMissing,
    );
    let client = seed.ready(&scratch);
    let user = register(&client);
    let cookie = client.post("/api/auth/login", None, credentials()).cookie();
    for index in 0..256 {
        client.post(
            "/api/threads/create",
            Some(&cookie),
            json!({ "content": format!("Seed thread {index}") }),
        );
    }
    let bios = ["A synthetic biography", "Another synthetic biography"];
    for bio in bios {
        client.post("/api/profiles/setBio", Some(&cookie), json!({ "bio": bio }));
    }
    seed.kill();

    let mut journal =
        persistence::open(scratch.data(), persistence::OpenMode::CreateIfMissing).unwrap();
    let loaded = journal.load_state().unwrap().unwrap();
    let initial = loaded.last_sequence as usize;
    let block = "Profiling.Users";
    let id = user.as_str().unwrap();
    let WireValue::Object(mut profile) = loaded.state.blocks[block].rows[id].clone() else {
        unreachable!();
    };
    let bio = profile.iter().position(|(key, _)| key == "bio").unwrap();
    let build = Instant::now();
    for index in initial..RECORDS {
        profile[bio].1 = WireValue::String(bios[index % bios.len()].into());
        let commit = ChangeSet {
            trace: TraceId(index as u64),
            now: 0,
            request: "setBio".into(),
            changes: vec![Change::Row {
                block: block.into(),
                id: id.into(),
                value: Some(WireValue::Object(profile.clone())),
            }],
        };
        journal
            .append(index as u64 + 1, &loaded.state.schema, &commit, None)
            .unwrap();
    }
    assert_eq!(journal.sync().unwrap(), RECORDS as u64);
    drop(journal);
    let log = fs::File::open(scratch.data().join("log-1")).unwrap();
    let log_bytes = log.metadata().unwrap().len();
    drop(log);
    eprintln!(
        "Built {RECORDS} change sets ({log_bytes} log bytes) in {:?}",
        build.elapsed()
    );

    let start = Instant::now();
    let mut server = Server::spawn(&scratch, 1, None, OpenMode::Existing);
    let client = server.ready(&scratch);
    let startup = start.elapsed();
    let profile = client
        .post("/api/profiles/get", Some(&cookie), json!({ "user": user }))
        .json;
    assert_eq!(profile["profile"]["bio"], bios[(RECORDS - 1) % 2]);

    let deadline = Instant::now() + Duration::from_secs(15);
    let build = loop {
        if let Some(line) = scratch
            .log()
            .lines()
            .find(|line| line.contains("snapshot saved at sequence"))
        {
            break line.to_owned();
        }
        assert!(Instant::now() < deadline, "snapshot was not reported");
        thread::sleep(Duration::from_millis(10));
    };
    let snapshot_bytes = fs::metadata(scratch.data().join(format!("snap-{RECORDS}")))
        .unwrap()
        .len();
    eprintln!("Launch to readiness {startup:?}; snapshot {snapshot_bytes} bytes; {build}");
    server.kill();
    measure_sync_latency(&verifier);
    assert!(
        startup <= STARTUP_BUDGET,
        "startup {startup:?} exceeded {STARTUP_BUDGET:?}"
    );
}

struct TimedJournal {
    file: Box<dyn Journal + Send>,
    samples: Arc<Mutex<Vec<Duration>>>,
    append_time: Duration,
}

impl Journal for TimedJournal {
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
        snapshot: Option<&Snapshot>,
    ) -> Result<(), JournalError> {
        let started = Instant::now();
        self.file.append(sequence, schema, commit, snapshot)?;
        self.append_time += started.elapsed();
        Ok(())
    }

    fn sync(&mut self) -> Result<u64, JournalError> {
        let started = Instant::now();
        let durable = self.file.sync()?;
        self.samples
            .lock()
            .unwrap()
            .push(std::mem::take(&mut self.append_time) + started.elapsed());
        Ok(durable)
    }

    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        self.file.checkpoint(snapshot)
    }
}

fn measure_sync_latency(verifier: &str) {
    let scratch = Scratch::new("sync-latency");
    let file = persistence::open(scratch.data(), persistence::OpenMode::CreateIfMissing).unwrap();
    let samples = Arc::new(Mutex::new(Vec::new()));
    let timed = TimedJournal {
        file,
        samples: Arc::clone(&samples),
        append_time: Duration::ZERO,
    };
    let verifier =
        PasswordVerifier::decode(&WireValue::String(verifier.into()), &WireCx::default()).unwrap();
    thread::scope(|scope| {
        let (listening, bound) = mpsc::sync_channel(1);
        let (stop, shutdown) = oneshot::channel::<()>();
        let settings = Settings {
            test_only: forum::drivers::addresses().collect(),
            commit_batch_writes: 1,
            bind: ([127, 0, 0, 1], 0).into(),
            on_listening: Box::new(move |addr, _| listening.send(addr).unwrap()),
            ..Settings::default()
        };
        let server = scope.spawn(move || {
            serve(
                |now, seed, entropy| {
                    forum::start_with_journal(
                        Computing::new("http://localhost:8080".into(), Some(verifier)),
                        now,
                        seed,
                        entropy,
                        Some(Box::new(timed)),
                    )
                },
                forum::http(),
                settings,
                async {
                    let _ = shutdown.await;
                },
            )
        });
        let addr = bound.recv_timeout(Duration::from_secs(10)).unwrap();
        let client = Client::new(addr);
        let deadline = Instant::now() + Duration::from_secs(10);
        while client.send("/health/ready", None, None).unwrap().status != 200 {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        register(&client);
        let cookie = client.post("/api/auth/login", None, credentials()).cookie();
        samples.lock().unwrap().clear();
        thread::scope(|load| {
            for client in 0..4 {
                let cookie = &cookie;
                load.spawn(move || {
                    let conn = Client::new(addr);
                    for index in 0..250 {
                        conn.post(
                            "/api/profiles/setBio",
                            Some(cookie),
                            json!({ "bio": format!("Client {client}, write {index}") }),
                        );
                    }
                });
            }
        });
        drop(stop);
        server.join().unwrap().unwrap();
    });
    let mut samples = samples.lock().unwrap();
    assert_eq!(samples.len(), 1_000);
    samples.sort_unstable();
    eprintln!(
        "Append + sync under four concurrent HTTP clients ({} flows): p50 {:?}, p95 {:?}, p99 {:?}, max {:?}",
        samples.len(),
        samples[499],
        samples[949],
        samples[989],
        samples[999]
    );
}
