use engine::Time;

use engine::{
    Reply,
    wire::{Value as Wire, Wire as _, object_from},
};
use forum::{
    drivers::{Retry, timer_step},
    generated::{LoginInput, SessioningSessionId},
    timing::values::Topic,
};

use super::*;

#[test]
fn cancelled_and_rescheduled_jobs_stay_quiet_and_missed_jobs_expire_in_order() {
    let scratch = Scratch::new("timers");
    let expiry = {
        let mut app = start(Some(file(&scratch.data(), OpenMode::CreateIfMissing)), NOW).unwrap();
        seed(&mut app);
        let Reply::Answered(login) = app.login(
            NOW,
            0,
            LoginInput {
                username: Username(USERNAME.into()),
                password: Password(PASSWORD.into()),
            },
        ) else {
            panic!("login failed")
        };
        login
    };
    let harness = Harness::open(Some(file(&scratch.data(), OpenMode::Existing)), NOW);
    let context = &harness.context;
    assert_eq!(
        timer_step(context, &mut Retry::default()).unwrap(),
        Some(expiry.expires_at.0)
    );

    let (early, tied, late, cancelled) = harness
        .writer
        .run(move |app, now, seed| {
            let entry = SessioningSessionId::decode(
                &Wire::String("Sessioning.Sessions~1".into()),
                app.wire(),
            )
            .unwrap();
            let jobs = app
                .without_reactions(now, seed, |direct| {
                    let late = direct
                        .timing
                        .schedule(entry, Topic("late".into()), Time(20))?;
                    assert_eq!(
                        direct
                            .timing
                            .schedule(entry, Topic("late".into()), Time(40))?,
                        late
                    );
                    let early = direct
                        .timing
                        .schedule(entry, Topic("early".into()), Time(30))?;
                    let cancelled =
                        direct
                            .timing
                            .schedule(entry, Topic("cancelled".into()), Time(20))?;
                    direct.timing.cancel(cancelled)?;
                    let tied = direct
                        .timing
                        .schedule(entry, Topic("tied".into()), Time(30))?;
                    Ok((early, tied, late, cancelled))
                })
                .unwrap();
            (
                jobs.0.encode(app.wire()),
                jobs.1.encode(app.wire()),
                jobs.2.encode(app.wire()),
                jobs.3.encode(app.wire()),
            )
        })
        .unwrap();
    harness.clock.store(20, Relaxed);
    for (job, expected) in [(&late, "JobNotDue"), (&cancelled, "JobNotFound")] {
        assert!(matches!(
            context.request("timing due", object_from([("job", job.clone())])).unwrap(),
            Reply::Failed(code) if code == expected
        ));
    }
    assert_eq!(
        timer_step(context, &mut Retry::default()).unwrap(),
        Some(30)
    );
    let session = expiry.session;
    let scheduled = expiry.expires_at.0;
    harness.finish().unwrap();

    let changes = Arc::new(Mutex::new(Vec::new()));
    let journal = ObservedJournal {
        file: file(&scratch.data(), OpenMode::Existing),
        changes: Arc::clone(&changes),
        fail_claim: false,
        claim: false,
        reject: None,
    };
    let harness = Harness::open(Some(Box::new(journal)), scheduled + 1);
    harness.clock.store(1, Relaxed);
    let context = &harness.context;
    assert_eq!(context.now().unwrap(), scheduled + 1);
    let cookie = format!("__Host-forum={}", session.0);
    let before_expiry_flow = Client::new(harness.addr)
        .send("/api/auth/me", Some(&cookie), Some(&json!({})))
        .unwrap();
    assert_eq!(before_expiry_flow.status, 401);
    assert_eq!(timer_step(context, &mut Retry::default()).unwrap(), None);
    assert_eq!(timer_step(context, &mut Retry::default()).unwrap(), None);
    assert!(
        harness
            .writer
            .run(|app, now, seed| {
                app.without_reactions(now, seed, |direct| Ok(direct.sessioning.get_expired()))
            })
            .unwrap()
            .unwrap()
            .is_empty()
    );
    let changes = changes.lock().unwrap();
    let removals: Vec<_> = changes
        .iter()
        .filter(|commit| commit.request == "timerDue")
        .map(|commit| {
            assert_eq!(commit.now, scheduled + 1);
            commit
                .changes
                .iter()
                .find_map(|change| match change {
                    Change::Row {
                        block,
                        id,
                        value: None,
                    } if block == "Timing.Jobs" => Some(id.as_str()),
                    _ => None,
                })
                .unwrap()
        })
        .collect();
    let Wire::String(early) = early else {
        panic!("job identity")
    };
    let Wire::String(late) = late else {
        panic!("job identity")
    };
    let Wire::String(tied) = tied else {
        panic!("job identity")
    };
    assert_eq!(
        removals,
        [
            early.as_str(),
            tied.as_str(),
            late.as_str(),
            "Timing.Jobs~1"
        ]
    );
    drop(changes);
    harness.finish().unwrap();
}

#[test]
fn pages_past_a_full_batch_of_poisoned_timers() {
    let scratch = Scratch::new("poisoned-timer");
    let journal = ObservedJournal {
        file: file(&scratch.data(), OpenMode::CreateIfMissing),
        changes: Arc::default(),
        fail_claim: false,
        claim: false,
        reject: Some(Box::new(|commit| {
            commit.request == "timerDue" && commit.changes.iter().any(|change| {
            matches!(change, Change::Row { block, id, value: None } if block == "Timing.Jobs" && id != "Timing.Jobs~66")
        })
        })),
    };
    let harness = Harness::open(Some(Box::new(journal)), NOW);
    let jobs = harness
        .writer
        .run(|app, now, seed_value| {
            seed(app);
            let Reply::Answered(_) = app.login(
                now,
                seed_value,
                LoginInput {
                    username: Username(USERNAME.into()),
                    password: Password(PASSWORD.into()),
                },
            ) else {
                panic!("login failed")
            };
            let entry = SessioningSessionId::decode(
                &Wire::String("Sessioning.Sessions~1".into()),
                app.wire(),
            )
            .unwrap();
            let jobs = app
                .without_reactions(now, seed_value, |direct| {
                    (1..=65)
                        .map(|index| {
                            direct
                                .timing
                                .schedule(entry, Topic(format!("job {index}")), Time(NOW))
                        })
                        .collect::<Result<Vec<_>, _>>()
                })
                .unwrap();
            jobs.into_iter()
                .map(|job| job.encode(app.wire()))
                .collect::<Vec<_>>()
        })
        .unwrap();
    let pending = |count, after| {
        let reply = harness
            .context
            .request(
                "timing pending",
                object_from([("limit", Wire::Integer(count)), ("after", after)]),
            )
            .unwrap();
        let Reply::Answered(answer) = reply else {
            panic!("expected due jobs")
        };
        answer.required_field("jobs").unwrap().clone()
    };
    assert_eq!(pending(0, Wire::Null), Wire::List(vec![]));
    assert_eq!(pending(1, Wire::Null), Wire::List(vec![jobs[0].clone()]));
    assert_eq!(
        pending(1, jobs[63].clone()),
        Wire::List(vec![jobs[64].clone()])
    );
    let mut retry = Retry::default();
    let deadline = timer_step(&harness.context, &mut retry).unwrap().unwrap();
    assert!(deadline > NOW);
    assert_eq!(pending(65, Wire::Null), Wire::List(jobs[..64].to_vec()));
    assert_eq!(
        timer_step(&harness.context, &mut retry).unwrap(),
        Some(deadline)
    );
    harness.finish().unwrap();
}
