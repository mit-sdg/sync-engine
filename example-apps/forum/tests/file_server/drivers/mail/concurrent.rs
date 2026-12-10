use std::{collections::BTreeSet, num::NonZeroUsize};

use super::*;

struct SlowFirstProvider {
    file: FileProvider,
    entered: mpsc::Sender<()>,
    resume: Mutex<mpsc::Receiver<()>>,
    delivered: mpsc::Sender<String>,
}

impl MailProvider for SlowFirstProvider {
    fn send(&self, key: &MailKey, mail: Mail<'_>, deadline: Instant) -> io::Result<()> {
        if mail.text == "first message" {
            self.entered.send(()).map_err(io::Error::other)?;
            self.resume
                .lock()
                .unwrap()
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .map_err(io::Error::other)?;
        }
        self.file.send(key, mail, deadline)?;
        self.delivered
            .send(key.to_string())
            .map_err(io::Error::other)
    }
}

#[test]
fn a_slow_send_leaves_other_senders_free_and_each_generation_is_delivered_once() {
    const MESSAGES: usize = 25;
    let scratch = Scratch::new("mail-concurrent");
    let spool = scratch.0.join("mail");
    let journal = file(&scratch.data(), OpenMode::CreateIfMissing);
    let (entered, sending) = mpsc::channel();
    let (resume, resumed) = mpsc::channel();
    let (delivered, delivery) = mpsc::channel();
    let (stop, stopping) = tokio::sync::oneshot::channel();
    let clock = Arc::new(AtomicU64::new(NOW));
    let tick = Arc::clone(&clock);
    let provider = SlowFirstProvider {
        file: FileProvider::new(spool.clone()).unwrap(),
        entered,
        resume: Mutex::new(resumed),
        delivered,
    };

    let server = thread::spawn(move || {
        serve(
            move |now, _, _| {
                let mut app = start(Some(journal), now)?;
                enqueue_many(&mut app, MESSAGES);
                Ok(app)
            },
            forum::http(),
            Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                clock: Box::new(move || tick.load(Relaxed)),
                drivers: vec![forum_drivers::mail_with_senders(
                    provider,
                    NonZeroUsize::new(3).unwrap(),
                )],
                test_only: TIMER_ADDRESSES.to_vec(),
                ..Settings::default()
            },
            async {
                let _ = stopping.await;
            },
        )
    });

    sending.recv_timeout(TEST_DEADLINE).unwrap();
    clock.store(NOW + LEASE, Relaxed);
    let mut keys = BTreeSet::new();
    for _ in 1..MESSAGES {
        let key = delivery.recv_timeout(TEST_DEADLINE).unwrap();
        assert!(!key.ends_with("~1-1"));
        assert!(keys.insert(key));
    }
    resume.send(()).unwrap();
    let first = delivery.recv_timeout(TEST_DEADLINE).unwrap();
    assert!(first.ends_with("~1-1"));
    assert!(keys.insert(first));
    stop.send(()).unwrap();
    server.join().unwrap().unwrap();

    let attempts = fs::read_to_string(spool.join("attempts")).unwrap();
    assert_eq!(attempts.lines().count(), MESSAGES);
    assert_eq!(
        attempts.lines().map(str::to_owned).collect::<BTreeSet<_>>(),
        keys
    );
    let files = fs::read_dir(&spool)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(".json").map(str::to_owned))
        .collect::<BTreeSet<_>>();
    assert_eq!(files, keys);

    let harness = Harness::open(
        Some(file(&scratch.data(), OpenMode::Existing)),
        NOW + 2 * LEASE,
    );
    let provider = FileProvider::new(spool.clone()).unwrap();
    assert_eq!(
        mail_step(&harness.context, &mut Retry::default(), &provider).unwrap(),
        None
    );
    assert_eq!(
        fs::read_to_string(spool.join("attempts")).unwrap(),
        attempts
    );
    harness.finish().unwrap();
}

#[test]
fn file_provider_uses_the_original_spool_and_only_cleans_staging_files() {
    use std::os::unix::fs::symlink;

    let scratch = Scratch::new("mail-spool-link");
    let first = scratch.0.join("first");
    let second = scratch.0.join("second");
    let link = scratch.0.join("mail");
    fs::create_dir(&first).unwrap();
    fs::create_dir(&second).unwrap();
    let other_files = [
        ".pending",
        ".pending-backup",
        ".pending-01",
        ".pending-18446744073709551616",
    ];
    for name in other_files
        .into_iter()
        .chain([".pending-1", ".pending-18446744073709551615"])
    {
        fs::write(first.join(name), "").unwrap();
    }
    fs::create_dir(first.join(".pending-2")).unwrap();
    symlink(&first, &link).unwrap();
    let provider = FileProvider::new(link.clone()).unwrap();
    assert!(!first.join(".pending-1").exists());
    assert!(!first.join(".pending-18446744073709551615").exists());
    for name in other_files {
        assert!(first.join(name).is_file());
    }
    assert!(first.join(".pending-2").is_dir());

    fs::remove_file(&link).unwrap();
    symlink(&second, &link).unwrap();
    let harness = Harness::open(None, NOW);
    harness
        .writer
        .run(|app, _, _| enqueue_many(app, 1))
        .unwrap();
    assert_eq!(
        mail_step(&harness.context, &mut Retry::default(), &provider).unwrap(),
        None
    );
    let attempts = fs::read_to_string(first.join("attempts")).unwrap();
    assert!(first.join(format!("{}.json", attempts.trim())).is_file());
    assert_eq!(fs::read_dir(&second).unwrap().count(), 0);
    harness.finish().unwrap();
}
