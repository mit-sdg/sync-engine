use engine::Served;

use super::*;

use file_oracle::Oracle;

pub(super) fn check_fixture_snapshots(steps: &[Step<'_>], known: &[&str]) {
    let directory = JournalDirectory::new("background");
    let copy = JournalDirectory::new("oracle");
    let (journal, mut oracle) = Oracle::open(
        &directory.0,
        &copy.0,
        persistence::OpenMode::CreateIfMissing,
        2_048,
        crate::rebuild_snapshot,
    );
    let mut app = start_journal_app(START, SEED, Arc::default(), Some(journal)).unwrap();
    let differences = replay(steps, "Hosting.Forums~1", &[], |step, now, seed, input| {
        let answer = execute(&mut app, step, now, seed, input);
        oracle.maintain(&app, || app.snapshot().unwrap(), now);
        app.run_after(now, seed);
        oracle.maintain(&app, || app.snapshot().unwrap(), now);
        answer
    });
    assert_eq!(differences, known, "\n{}", differences.join("\n"));
    assert!(oracle.rollovers > 1);
    app.finish_journal().unwrap();
    oracle.check_tail(&app, &app.snapshot().unwrap());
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

    let directory = JournalDirectory::new("background");
    let copy = JournalDirectory::new("oracle");
    fs::write(
        directory.0.join("log-1"),
        include_bytes!("../fixtures/pre-drivers-store/log-1"),
    )
    .unwrap();
    let (journal, mut oracle) = Oracle::open(
        &directory.0,
        &copy.0,
        persistence::OpenMode::Existing,
        1,
        crate::rebuild_snapshot,
    );
    let mut app = start_journal_app(START, SEED, Arc::default(), Some(journal)).unwrap();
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
    oracle.maintain(&app, || app.snapshot().unwrap(), START + 1);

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
        oracle.maintain(&app, || app.snapshot().unwrap(), time);
    }
    app.finish_journal().unwrap();
    oracle.check_tail(&app, &app.snapshot().unwrap());
    drop(app);
    let state = persistence::read_state(&directory.0).unwrap().state.blocks;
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
