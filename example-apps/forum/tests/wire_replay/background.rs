use std::{
    thread,
    time::{Duration, Instant},
};

use engine::{Served, persistence::LoadedState};

use super::*;

struct Comparison {
    journal: JournalDirectory,
    copy: JournalDirectory,
    last: u64,
    rollovers: usize,
}

impl Comparison {
    fn new() -> Self {
        Self {
            journal: JournalDirectory::new("background"),
            copy: JournalDirectory::new("snapshot-oracle"),
            last: 0,
            rollovers: 0,
        }
    }

    fn open(&self, limit: u64) -> Box<dyn Journal> {
        persistence::open_with_snapshots(
            &self.journal.0,
            persistence::OpenMode::CreateIfMissing,
            limit,
            crate::rebuild_snapshot,
        )
        .unwrap()
    }

    fn check(&mut self, app: &App, now: u64) {
        let sequence = app.sequences().durable;
        app.maintain_journal(now).unwrap();
        if sequence == self.last
            || !self
                .journal
                .0
                .join(format!("log-{}", sequence + 1))
                .exists()
        {
            return;
        }
        self.last = sequence;
        self.rollovers += 1;

        let name = format!("snap-{sequence}");
        let path = self.journal.0.join(&name);
        let deadline = Instant::now() + Duration::from_secs(10);
        let actual = loop {
            if let Ok(bytes) = fs::read(&path) {
                break bytes;
            }
            assert!(Instant::now() < deadline, "missing {name}");
            app.maintain_journal(now).unwrap();
            thread::sleep(Duration::from_millis(2));
        };

        // Only the worker can add a snapshot, and the writer is idle at this boundary.
        // Retention can still remove files while the oracle copies them.
        loop {
            match self.copy_oracle(&name) {
                Ok(()) => break,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    assert!(Instant::now() < deadline);
                }
                Err(error) => panic!("copying the journal: {error}"),
            }
        }
        let mut journal = self.copy.open();
        let loaded = journal.load_state().unwrap().unwrap();
        assert_eq!(loaded.last_sequence, sequence);
        journal.checkpoint(&app.snapshot().unwrap()).unwrap();
        assert!(
            fs::read(self.copy.0.join(&name)).unwrap() == actual,
            "{name} differs"
        );
    }

    fn copy_oracle(&self, snapshot: &str) -> std::io::Result<()> {
        for entry in fs::read_dir(&self.copy.0)? {
            fs::remove_file(entry?.path())?;
        }
        for entry in fs::read_dir(&self.journal.0)? {
            let entry = entry?;
            let name = entry.file_name();
            let text = name.to_string_lossy();
            if name != snapshot && (text.starts_with("log-") || text.starts_with("snap-")) {
                fs::copy(entry.path(), self.copy.0.join(name))?;
            }
        }
        Ok(())
    }

    fn finish(&self, app: App) -> LoadedState {
        let expected = app.snapshot().unwrap();
        drop(app);
        let loaded = persistence::read_state(&self.journal.0).unwrap();
        let recovered =
            start_journal_app(START, SEED, Arc::default(), Some(self.journal.open())).unwrap();
        assert_eq!(recovered.snapshot().unwrap(), expected);
        loaded
    }
}

pub(super) fn check_fixture_snapshots(steps: &[Step<'_>], known: &[&str]) {
    let mut comparison = Comparison::new();
    let mut app =
        start_journal_app(START, SEED, Arc::default(), Some(comparison.open(2_048))).unwrap();
    let differences = replay(steps, "Hosting.Forums~1", &[], |step, now, seed, input| {
        let answer = execute(&mut app, step, now, seed, input);
        comparison.check(&app, now);
        app.run_after(now, seed);
        comparison.check(&app, now);
        answer
    });
    assert_eq!(differences, known, "\n{}", differences.join("\n"));
    assert!(comparison.rollovers > 1);
    comparison.finish(app);
}

#[test]
fn live_snapshot_keeps_a_deleted_identity_claim_timer_and_pruned_key() {
    use crate::generated::{AuthenticatingUserId, MailingMessageId, SessioningSessionId};
    use crate::timing::values::Topic;
    use engine::{
        Reply, RequestReply, Time,
        application::RequestKey,
        wire::{Wire, object},
    };

    let mut comparison = Comparison::new();
    fs::write(
        comparison.journal.0.join("log-1"),
        include_bytes!("../fixtures/pre-drivers-store/log-1"),
    )
    .unwrap();
    let mut app = start_journal_app(START, SEED, Arc::default(), Some(comparison.open(1))).unwrap();
    let user =
        AuthenticatingUserId::decode(&Value::String("Authenticating.Users~1".into()), app.wire())
            .unwrap();
    let message =
        MailingMessageId::decode(&Value::String("Mailing.Messages~1".into()), app.wire()).unwrap();
    let session = app
        .without_reactions(START + 1, SEED, |direct| {
            direct.mailing.claim(message)?;
            let session = direct.sessioning.start(user)?;
            let deleted = direct.sessioning.start(user)?.session;
            direct.sessioning.end(deleted)?;
            direct.timing.schedule(
                SessioningSessionId::from_ref(session.entry.into()),
                Topic("snapshot".into()),
                Time(START + 500),
            )?;
            Ok(session.session)
        })
        .unwrap();
    comparison.check(&app, START + 1);

    let create = REQUESTS
        .iter()
        .find(|request| request.address == "/threads/create")
        .unwrap();
    let input = object(vec![
        ("session", session.encode(app.wire())),
        ("content", Value::String("A keyed write".into())),
    ]);
    for (nonce, time) in [(1, START + 2), (2, START + 102)] {
        let key = RequestKey::parse(
            &format!("{time}.{nonce:032x}"),
            time,
            50,
            Some("session"),
            false,
        )
        .unwrap();
        assert!(matches!(
            create.run_keyed(&mut app, (time, SEED), &input, key),
            RequestReply::Fresh(Reply::Answered(_))
        ));
        comparison.check(&app, time);
    }
    let loaded = comparison.finish(app);
    let state = loaded.state.blocks;
    let sessions = &state["Sessioning.Sessions"];
    assert!(sessions.counter.unwrap() > sessions.rows.len() as u64);
    assert!(!sessions.rows.contains_key(&format!(
        "Sessioning.Sessions~{}",
        sessions.counter.unwrap()
    )));
    assert!(state["Mailing.Messages"].rows.values().any(|row| {
        row.required_field("stage")
            .and_then(|stage| stage.required_field("kind"))
            == Ok(&Value::String("Attempting".into()))
    }));
    assert!(!state["Timing.Jobs"].rows.is_empty());
    assert_eq!(
        state["$requesting.prunedThrough"].singleton,
        Some(Some(Value::Integer(i128::from(START + 2))))
    );
}
