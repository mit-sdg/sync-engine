#[path = "mail/concurrent.rs"]
mod concurrent;

use std::io::{self, BufRead, BufReader};

use engine::{
    Reply,
    wire::{Value as Wire, Wire as _, object_from},
};
use tasks::{
    drivers::{FileProvider, Mail, MailKey, MailProvider, Retry, mail_step},
    generated::{Direct, MailingMessageId},
    mailing::values::{Html, Recipient, Subject},
};

use super::*;

const LEASE: u64 = 60_000;
const TIMER_ADDRESSES: [&str; 3] = ["timing next", "timing pending", "timing due"];

fn queue(
    direct: &mut Direct<'_, '_>,
    key: TaskingTaskId,
    text: &str,
) -> Result<MailingMessageId, &'static str> {
    direct.mailing.enqueue(
        key,
        Recipient("member@example.test".into()),
        Subject("Tasks mail".into()),
        text.into(),
        Html(format!("<p>{text}</p>")),
    )
}

fn enqueue(app: &mut App, key: TaskingTaskId, text: &str) -> Wire {
    let message = app
        .without_reactions(NOW, 0, |mut direct| queue(&mut direct, key, text))
        .unwrap();
    message.encode(app.wire())
}

fn answered(reply: Reply<Wire, &'static str>) -> Wire {
    match reply {
        Reply::Answered(answer) => answer,
        other => panic!("expected an answer, got {other:?}"),
    }
}

struct CrashProvider {
    provider: FileProvider,
    accepted: bool,
}

impl MailProvider for CrashProvider {
    fn send(&self, key: &MailKey, mail: Mail<'_>, deadline: Instant) -> io::Result<()> {
        if self.accepted {
            self.provider.send(key, mail, deadline)?;
        }
        println!("send boundary");
        loop {
            thread::park();
        }
    }
}

#[test]
#[ignore = "subprocess of mail_is_reclaimed_after_either_crash_boundary"]
fn serve_to_mail_crash_boundary() {
    let Some(path) = std::env::var_os("TASKS_MAIL_CRASH_TEST").map(PathBuf::from) else {
        return;
    };
    let journal = file(&path.join("store"), OpenMode::Existing);
    let provider = CrashProvider {
        provider: FileProvider::new(path.join("mail")).unwrap(),
        accepted: std::env::var_os("TASKS_MAIL_CRASH_ACCEPTED").is_some(),
    };
    serve(
        move |now, _, _| start(Some(journal), now),
        tasks::http(),
        Settings {
            bind: ([127, 0, 0, 1], 0).into(),
            clock: Box::new(|| NOW),
            drivers: vec![tasks_drivers::mail(provider)],
            test_only: TIMER_ADDRESSES.to_vec(),
            ..Settings::default()
        },
        std::future::pending(),
    )
    .unwrap();
}

#[test]
fn mail_is_reclaimed_after_either_crash_boundary() {
    for accepted in [false, true] {
        let scratch = Scratch::new("mail-crash");
        {
            let mut app =
                start(Some(file(&scratch.data(), OpenMode::CreateIfMissing)), NOW).unwrap();
            let key = seed(&mut app);
            enqueue(&mut app, key, "durable");
        }
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--ignored",
                "--exact",
                "--nocapture",
                "drivers::mail::serve_to_mail_crash_boundary",
            ])
            .env("TASKS_MAIL_CRASH_TEST", &scratch.0)
            .env_remove("TASKS_MAIL_CRASH_ACCEPTED")
            .stdout(Stdio::piped());
        if accepted {
            command.env("TASKS_MAIL_CRASH_ACCEPTED", "1");
        }
        let mut child = command.spawn().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (marker, wait) = mpsc::sync_channel(1);
        let read = thread::spawn(move || {
            let reached = BufReader::new(stdout)
                .lines()
                .any(|line| line.unwrap() == "send boundary");
            let _ = marker.send(reached);
        });
        let reached = wait.recv_timeout(TEST_DEADLINE);
        let _ = child.kill();
        assert_eq!(child.wait().unwrap().signal(), Some(9));
        read.join().unwrap();
        assert!(reached.unwrap());

        let spool = scratch.0.join("mail");
        let provider = FileProvider::new(spool.clone()).unwrap();
        let harness = Harness::open(
            Some(file(&scratch.data(), OpenMode::Existing)),
            NOW + LEASE - 1,
        );
        assert_eq!(
            mail_step(&harness.context, &mut Retry::default(), &provider).unwrap(),
            Some(NOW + LEASE)
        );
        harness.clock.store(NOW + LEASE, Relaxed);
        assert_eq!(
            mail_step(&harness.context, &mut Retry::default(), &provider).unwrap(),
            None
        );
        assert_eq!(
            mail_step(&harness.context, &mut Retry::default(), &provider).unwrap(),
            None
        );
        let attempts = fs::read_to_string(spool.join("attempts")).unwrap();
        let attempts: Vec<_> = attempts.lines().collect();
        assert_eq!(attempts.len(), 1 + usize::from(accepted));
        assert!(attempts.iter().all(|key| *key == attempts[0]));
        assert_eq!(
            fs::read_dir(&spool)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|file| file
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "json"))
                .count(),
            1
        );
        let store: String = harness
            .context
            .store_id()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert!(attempts[0].starts_with(&store));
        harness.finish().unwrap();
    }
}

#[test]
fn claims_compete_and_late_reports_cannot_change_a_new_generation() {
    let scratch = Scratch::new("mail-generations");
    let harness = Harness::open(None, NOW);
    let (message, key) = harness
        .writer
        .run(|app, _, _| {
            let key = seed(app);
            (enqueue(app, key, "first"), key)
        })
        .unwrap();
    let context = &harness.context;
    let claim = || {
        context
            .request("mail claim", object_from([("message", message.clone())]))
            .unwrap()
    };
    let attempts = thread::scope(|scope| {
        let other = scope.spawn(claim);
        [claim(), other.join().unwrap()]
    });
    assert_eq!(
        attempts
            .iter()
            .filter(|reply| matches!(reply, Reply::Failed("NotClaimable")))
            .count(),
        1
    );
    let attempt = attempts
        .into_iter()
        .find_map(|reply| match reply {
            Reply::Answered(value) => Some(value),
            _ => None,
        })
        .unwrap();
    let generation = attempt.required_field("generation").unwrap().clone();
    let sent = || {
        answered(
            context
                .report(
                    "mail sent",
                    object_from([
                        ("message", message.clone()),
                        ("generation", generation.clone()),
                    ]),
                )
                .unwrap(),
        )
    };
    let failure = || {
        answered(
            context
                .report(
                    "mail failed",
                    object_from([
                        ("message", message.clone()),
                        ("generation", generation.clone()),
                        (
                            "attempts",
                            attempt.required_field("attempts").unwrap().clone(),
                        ),
                        ("reason", Wire::String("busy".into())),
                    ]),
                )
                .unwrap(),
        )
    };
    let spool = scratch.0.join("mail");
    let provider = FileProvider::new(spool.clone()).unwrap();
    failure();
    harness.clock.store(NOW + LEASE / 2, Relaxed);
    failure();
    assert_eq!(
        mail_step(context, &mut Retry::default(), &provider).unwrap(),
        Some(NOW + LEASE)
    );
    harness.clock.store(NOW + LEASE, Relaxed);
    assert_eq!(
        mail_step(context, &mut Retry::default(), &provider).unwrap(),
        None
    );
    sent();
    assert_eq!(
        harness
            .writer
            .run(move |app, _, _| enqueue(app, key, "new generation"))
            .unwrap(),
        message
    );
    sent();
    failure();
    assert_eq!(
        mail_step(context, &mut Retry::default(), &provider).unwrap(),
        None
    );
    let attempts = fs::read_to_string(spool.join("attempts")).unwrap();
    let keys: Vec<_> = attempts.lines().collect();
    assert_eq!(keys.len(), 2);
    assert!(keys[0].ends_with("-1"));
    assert!(keys[1].ends_with("-2"));
    let delivered = fs::read_to_string(spool.join(format!("{}.json", keys[1]))).unwrap();
    assert!(delivered.contains("new generation"));
    harness.finish().unwrap();
}

#[test]
fn rolled_back_mail_and_a_failed_claim_sync_never_reach_the_provider() {
    let scratch = Scratch::new("mail-sync");
    let journal = ObservedJournal {
        file: file(&scratch.data(), OpenMode::CreateIfMissing),
        changes: Arc::default(),
        fail_claim: true,
        claim: false,
        reject: None,
    };
    let harness = Harness::open(Some(Box::new(journal)), NOW);
    let context = &harness.context;
    let spool = scratch.0.join("mail");
    let provider = FileProvider::new(spool.clone()).unwrap();
    let key = harness
        .writer
        .run(|app, _, _| {
            let key = seed(app);
            let rollback = app.without_reactions(NOW, 0, |mut direct| {
                queue(&mut direct, key, "rolled back")?;
                Err::<(), _>("Refused")
            });
            assert_eq!(rollback, Err(engine::Failure::Refused("Refused")));
            key
        })
        .unwrap();
    assert_eq!(
        mail_step(context, &mut Retry::default(), &provider).unwrap(),
        None
    );
    let before = context.durable_sequence();
    assert_eq!(context.wait_past(before, Some(NOW)), Wake::Deadline);
    harness
        .writer
        .run(move |app, _, _| enqueue(app, key, "failed claim"))
        .unwrap();
    assert!(matches!(context.wait_past(before, None), Wake::Advanced(_)));
    assert!(mail_step(context, &mut Retry::default(), &provider).is_err());
    assert!(!spool.join("attempts").exists());
    assert!(matches!(harness.finish(), Err(ServeError::WriterStopped)));
}

struct GatedProvider {
    entered: mpsc::SyncSender<()>,
    resume: Mutex<mpsc::Receiver<()>>,
    file: FileProvider,
}

impl MailProvider for GatedProvider {
    fn send(&self, key: &MailKey, mail: Mail<'_>, deadline: Instant) -> io::Result<()> {
        self.entered.send(()).map_err(io::Error::other)?;
        self.resume
            .lock()
            .unwrap()
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(io::Error::other)?;
        self.file.send(key, mail, deadline)
    }
}

#[test]
fn shutdown_wakes_drivers_and_commits_the_in_flight_report() {
    let scratch = Scratch::new("mail-shutdown");
    {
        let mut app = start(Some(file(&scratch.data(), OpenMode::CreateIfMissing)), NOW).unwrap();
        let key = seed(&mut app);
        enqueue(&mut app, key, "shutdown");
    }

    let journal = file(&scratch.data(), OpenMode::Existing);
    let (entered, sending) = mpsc::sync_channel(1);
    let (resume, resumed) = mpsc::channel();
    let (stop, stopping) = tokio::sync::oneshot::channel();
    let (awake, wake) = mpsc::sync_channel(1);
    let provider = GatedProvider {
        entered,
        resume: Mutex::new(resumed),
        file: FileProvider::new(scratch.0.join("mail")).unwrap(),
    };
    let server = thread::spawn(move || {
        serve(
            move |now, _, _| start(Some(journal), now),
            tasks::http(),
            Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                clock: Box::new(|| NOW),
                drivers: vec![
                    tasks_drivers::mail(provider),
                    Driver::new(TIMER_ADDRESSES, &["Timing"], move |context| {
                        loop {
                            let sequence = context.durable_sequence();
                            if context.wait_past(sequence, None) == Wake::Stopping {
                                awake.send(()).unwrap();
                                return;
                            }
                        }
                    }),
                ],
                ..Settings::default()
            },
            async {
                let _ = stopping.await;
            },
        )
    });
    sending.recv_timeout(TEST_DEADLINE).unwrap();
    stop.send(()).unwrap();
    wake.recv_timeout(TEST_DEADLINE).unwrap();
    resume.send(()).unwrap();
    server.join().unwrap().unwrap();

    let harness = Harness::open(Some(file(&scratch.data(), OpenMode::Existing)), NOW + LEASE);
    let provider = FileProvider::new(scratch.0.join("mail")).unwrap();
    assert_eq!(
        mail_step(&harness.context, &mut Retry::default(), &provider).unwrap(),
        None
    );
    assert_eq!(
        fs::read_to_string(scratch.0.join("mail/attempts"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    harness.finish().unwrap();
}

#[test]
fn an_http_task_delivers_the_rendered_reminder_only_when_eligible() {
    let scratch = Scratch::new("mail-reminder");
    let harness = Harness::open(Some(file(&scratch.data(), OpenMode::CreateIfMissing)), NOW);
    let client = Client::new(harness.addr);
    let user = register(&client);
    let cookie = client.post("/api/auth/login", None, credentials()).cookie();
    let bob = client
        .post(
            "/api/auth/register",
            None,
            json!({"username": "bob", "password": PASSWORD}),
        )
        .json["user"]
        .clone();
    client.post(
        "/api/auth/setEmail",
        Some(&cookie),
        json!({"email": " ALICE@example.test "}),
    );
    for (title, assignee, end) in [
        ("Review <draft> & notes", user.clone(), None),
        ("Unassigned", Value::Null, None),
        ("Missing email", bob, None),
        ("Finished", user.clone(), Some("/api/tasks/finish")),
        ("Canceled", user.clone(), Some("/api/tasks/cancel")),
    ] {
        let task = client
            .post(
                "/api/tasks/add",
                Some(&cookie),
                json!({"title": title, "dueAt": NOW + 1}),
            )
            .json["task"]
            .clone();
        if !assignee.is_null() {
            client.post(
                "/api/tasks/assign",
                Some(&cookie),
                json!({"task": task, "assignee": assignee}),
            );
        }
        if let Some(end) = end {
            client.post(end, Some(&cookie), json!({"task": task}));
        }
    }

    assert_eq!(
        tasks_drivers::timer_step(&harness.context, &mut Retry::default()).unwrap(),
        Some(NOW + 1)
    );
    harness.clock.store(NOW + 1, Relaxed);
    assert_eq!(
        tasks_drivers::timer_step(&harness.context, &mut Retry::default()).unwrap(),
        None
    );

    let spool = scratch.0.join("mail");
    let provider = FileProvider::new(spool.clone()).unwrap();
    assert_eq!(
        mail_step(&harness.context, &mut Retry::default(), &provider).unwrap(),
        None
    );
    let attempts = fs::read_to_string(spool.join("attempts")).unwrap();
    assert_eq!(attempts.lines().count(), 1);
    let delivered = fs::read_to_string(spool.join(format!("{}.json", attempts.trim()))).unwrap();
    let mail: Value = serde_json::from_str(&delivered).unwrap();
    assert_eq!(mail["recipient"], "alice@example.test");
    assert_eq!(mail["subject"], "Task due: Review <draft> & notes");
    assert_eq!(mail["text"], "Your task is due: Review <draft> & notes");
    assert_eq!(
        mail["html"],
        "<p>Your task is due: Review &lt;draft&gt; &amp; notes</p>"
    );
    assert_eq!(
        mail_step(&harness.context, &mut Retry::default(), &provider).unwrap(),
        None
    );
    harness.finish().unwrap();
}

#[test]
fn only_a_durable_change_to_a_watched_concept_advances_the_wait() {
    for durable in [false, true] {
        let scratch = Scratch::new("watched-concepts");
        let journal = durable.then(|| file(&scratch.data(), OpenMode::CreateIfMissing));
        let harness = Harness::open(journal, NOW);
        let context = &harness.context;
        let sequence = context.durable_sequence();

        let key = harness.writer.run(|app, _, _| seed(app)).unwrap();
        assert!(context.durable_sequence() > sequence);
        assert_eq!(context.wait_past(sequence, Some(NOW)), Wake::Deadline);

        let sequence = context.durable_sequence();
        harness
            .writer
            .run(move |app, _, _| enqueue(app, key, "watched"))
            .unwrap();
        let changed = context.durable_sequence();
        assert!(changed > sequence);
        assert_eq!(
            context.wait_past(sequence, Some(NOW)),
            Wake::Advanced(changed)
        );
        harness.finish().unwrap();
    }
}

struct ReportingProvider {
    file: FileProvider,
    delivered: mpsc::Sender<()>,
}

impl MailProvider for ReportingProvider {
    fn send(&self, key: &MailKey, mail: Mail<'_>, deadline: Instant) -> io::Result<()> {
        self.file.send(key, mail, deadline)?;
        self.delivered.send(()).map_err(io::Error::other)
    }
}

#[test]
fn a_faulted_claim_retries_on_a_quiet_server() {
    let scratch = Scratch::new("mail-claim-fault");
    {
        let mut app = start(Some(file(&scratch.data(), OpenMode::CreateIfMissing)), NOW).unwrap();
        let key = seed(&mut app);
        enqueue(&mut app, key, "before fault");
    }
    let (rejected, rejection) = mpsc::sync_channel(1);
    let (delivered, delivery) = mpsc::channel();
    let mut rejected = Some(rejected);
    let journal = ObservedJournal {
        file: file(&scratch.data(), OpenMode::Existing),
        changes: Arc::default(),
        fail_claim: false,
        claim: false,
        reject: Some(Box::new(move |commit| {
            if commit.request == "claimMail"
                && let Some(rejected) = rejected.take()
            {
                rejected.send(()).unwrap();
                true
            } else {
                false
            }
        })),
    };
    let provider = ReportingProvider {
        file: FileProvider::new(scratch.0.join("mail")).unwrap(),
        delivered,
    };
    let (listening, bound) = mpsc::sync_channel(1);
    let (stop, stopping) = tokio::sync::oneshot::channel();
    let started = Instant::now();
    let server = thread::spawn(move || {
        serve(
            move |now, _, _| start(Some(Box::new(journal)), now),
            tasks::http(),
            Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                clock: Box::new(move || NOW + started.elapsed().as_millis() as u64),
                drivers: vec![tasks_drivers::mail(provider)],
                test_only: TIMER_ADDRESSES.to_vec(),
                on_listening: Box::new(move |addr, writer| listening.send((addr, writer)).unwrap()),
                ..Settings::default()
            },
            async {
                let _ = stopping.await;
            },
        )
    });
    let (addr, _) = bound.recv_timeout(TEST_DEADLINE).unwrap();
    rejection.recv_timeout(TEST_DEADLINE).unwrap();
    delivery.recv_timeout(TEST_DEADLINE).unwrap();
    assert_eq!(
        Client::new(addr)
            .send("/health/ready", None, None)
            .unwrap()
            .status,
        200
    );
    stop.send(()).unwrap();
    server.join().unwrap().unwrap();
}

struct BlockingProvider {
    entered: mpsc::Sender<()>,
    resume: Mutex<mpsc::Receiver<()>>,
}

impl MailProvider for BlockingProvider {
    fn send(&self, _: &MailKey, _: Mail<'_>, _: Instant) -> io::Result<()> {
        self.entered.send(()).unwrap();
        self.resume.lock().unwrap().recv().map_err(io::Error::other)
    }
}

#[test]
fn shutdown_drains_the_writer_with_a_provider_still_blocked() {
    shutdown_with_provider_blocked(Shutdown::Signal);
}

#[test]
fn a_coordinator_panic_stops_the_server_with_a_provider_still_blocked() {
    shutdown_with_provider_blocked(Shutdown::CoordinatorPanic);
}

enum Shutdown {
    Signal,
    CoordinatorPanic,
}

fn shutdown_with_provider_blocked(shutdown: Shutdown) {
    let scratch = Scratch::new("mail-blocked-shutdown");
    {
        let mut app = start(Some(file(&scratch.data(), OpenMode::CreateIfMissing)), NOW).unwrap();
        let key = seed(&mut app);
        enqueue(&mut app, key, "recover me");
    }
    let journal = file(&scratch.data(), OpenMode::Existing);
    let (entered, sending) = mpsc::channel();
    let (unblock, resume) = mpsc::channel();
    let (finished, result) = mpsc::channel();
    let (stop, stopping) = tokio::sync::oneshot::channel();
    let panic = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let panic_in_clock = Arc::clone(&panic);
    let server = thread::spawn(move || {
        finished
            .send(serve(
                move |now, _, _| start(Some(journal), now),
                tasks::http(),
                Settings {
                    bind: ([127, 0, 0, 1], 0).into(),
                    clock: Box::new(move || {
                        assert!(
                            !panic_in_clock.load(Relaxed)
                                || thread::current().name() != Some("app-driver"),
                            "coordinator clock panicked"
                        );
                        NOW
                    }),
                    driver_shutdown_timeout: Duration::from_millis(20),
                    drivers: vec![tasks_drivers::mail(BlockingProvider {
                        entered,
                        resume: Mutex::new(resume),
                    })],
                    test_only: TIMER_ADDRESSES.to_vec(),
                    ..Settings::default()
                },
                async {
                    let _ = stopping.await;
                },
            ))
            .unwrap();
    });
    sending.recv_timeout(TEST_DEADLINE).unwrap();
    let stop = match shutdown {
        Shutdown::Signal => {
            stop.send(()).unwrap();
            None
        }
        Shutdown::CoordinatorPanic => {
            panic.store(true, Relaxed);
            Some(stop)
        }
    };
    let completed = result.recv_timeout(Duration::from_secs(5));
    let _ = unblock.send(());
    if let Some(stop) = stop {
        let _ = stop.send(());
    }
    server.join().unwrap();
    let completed = completed.unwrap();
    match shutdown {
        Shutdown::Signal => completed.unwrap(),
        Shutdown::CoordinatorPanic => {
            assert!(matches!(completed, Err(ServeError::Driver(_))));
        }
    }
    let harness = Harness::open(Some(file(&scratch.data(), OpenMode::Existing)), NOW);
    let spool = scratch.0.join("mail");
    let provider = FileProvider::new(spool.clone()).unwrap();
    let mut retry = Retry::default();
    assert_eq!(
        mail_step(&harness.context, &mut retry, &provider).unwrap(),
        Some(NOW + LEASE)
    );
    assert!(!spool.join("attempts").exists());
    harness.clock.store(NOW + LEASE, Relaxed);
    assert_eq!(
        mail_step(&harness.context, &mut retry, &provider).unwrap(),
        None
    );
    assert_eq!(
        fs::read_to_string(spool.join("attempts"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    harness.finish().unwrap();
}

#[test]
fn pages_past_a_full_batch_of_poisoned_messages() {
    let scratch = Scratch::new("poisoned-mail");
    let journal = ObservedJournal {
        file: file(&scratch.data(), OpenMode::CreateIfMissing),
        changes: Arc::default(),
        fail_claim: false,
        claim: false,
        reject: Some(Box::new(|commit| {
            commit.request == "claimMail" && commit.changes.iter().any(|change| {
            matches!(change, Change::Row { block, id, .. } if block == "Mailing.Messages" && id != "Mailing.Messages~9")
        })
        })),
    };
    let harness = Harness::open(Some(Box::new(journal)), NOW);
    harness
        .writer
        .run(|app, _, _| enqueue_many(app, 9))
        .unwrap();
    let spool = scratch.0.join("mail");
    let provider = FileProvider::new(spool.clone()).unwrap();
    let mut retry = Retry::default();
    let deadline = mail_step(&harness.context, &mut retry, &provider)
        .unwrap()
        .unwrap();
    assert!(deadline > NOW);
    let attempts = fs::read_to_string(spool.join("attempts")).unwrap();
    assert_eq!(attempts.lines().count(), 1);
    assert!(attempts.trim().contains("Mailing.Messages~9-"));
    assert_eq!(
        mail_step(&harness.context, &mut retry, &provider).unwrap(),
        Some(deadline)
    );
    harness.clock.store(deadline, Relaxed);
    let next = mail_step(&harness.context, &mut retry, &provider)
        .unwrap()
        .unwrap();
    assert!(next - deadline > deadline - NOW);
    harness.finish().unwrap();
}

fn enqueue_many(app: &mut App, count: usize) {
    let first = seed(app);
    enqueue(app, first, "first message");
    for index in 2..=count {
        let key = app
            .without_reactions(NOW, 0, |direct| {
                direct
                    .tasking
                    .add(Title(format!("Task {index}")), engine::Time(100))
            })
            .unwrap();
        enqueue(app, key, "another message");
    }
}
