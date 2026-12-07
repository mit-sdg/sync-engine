use engine::{Failure, Fault, FaultKind, Origin, Promise, Store};

use crate::{flagging, publishing, sessioning};

#[test]
fn publishing_keeps_the_time_only_while_published() {
    use publishing::{
        Actions, ArchiveRefusal, DraftRefusal, PublishRefusal, Publishing, Queries, Status,
    };

    let mut store = Store::new().unwrap();
    let mut state = publishing::State::new(&mut store).unwrap();
    let external = Origin::new(&mut store).unwrap();
    let item = store
        .startup(0, 0, |flow| {
            let item = publishing::Item::bind(external.allocate(flow)?);
            assert_eq!(Publishing.status(&state.read_tx(flow)?, item), None);
            assert_eq!(
                Publishing.publish(&mut state.tx(flow)?, item),
                Err(PublishRefusal::NotADraft)
            );
            Publishing.draft(&mut state.tx(flow)?, item).unwrap();
            Ok::<_, Fault>(item)
        })
        .unwrap();
    assert_eq!(
        store.flow(41, 0, |flow| Publishing
            .draft(&mut state.tx(flow).unwrap(), item)),
        Err(Failure::Refused(DraftRefusal::AlreadyKnown))
    );
    let published_at = store
        .flow(42, 0, |flow| {
            let read = state.read_tx(flow).unwrap();
            assert_eq!(Publishing.status(&read, item), Some(Status::Draft));
            assert!(Publishing.published(&read).is_empty());
            Publishing.publish(&mut state.tx(flow).unwrap(), item)
        })
        .unwrap();
    assert_eq!(published_at.0, 42);
    assert_eq!(
        store.flow(43, 0, |flow| Publishing
            .publish(&mut state.tx(flow).unwrap(), item)),
        Err(Failure::Refused(PublishRefusal::NotADraft))
    );
    store
        .flow(44, 0, |flow| {
            let read = state.read_tx(flow).unwrap();
            assert_eq!(Publishing.status(&read, item), Some(Status::Published));
            let rows = Publishing.published(&read);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].item, item);
            assert_eq!(rows[0].published_at, published_at);
            Publishing.archive(&mut state.tx(flow).unwrap(), item)
        })
        .unwrap();
    assert_eq!(
        store.flow(45, 0, |flow| Publishing
            .archive(&mut state.tx(flow).unwrap(), item)),
        Err(Failure::Refused(ArchiveRefusal::NotPublished))
    );
    store
        .flow(46, 0, |flow| {
            let read = state.read_tx(flow)?;
            assert!(Publishing.published(&read).is_empty());
            assert_eq!(Publishing.status(&read, item), Some(Status::Archived));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn only_one_open_flag_per_reporter_and_target() {
    use flagging::{
        Actions, FlagDetailsRow, FlagRefusal, Flagging, Queries, Stage,
        values::{Explanation, Reason},
    };

    let mut store = Store::new().unwrap();
    let mut state = flagging::State::new(&mut store).unwrap();
    let people = Origin::new(&mut store).unwrap();
    let posts = Origin::new(&mut store).unwrap();
    let (reporter, target) = store
        .startup(0, 0, |flow| {
            Ok::<_, Fault>((
                flagging::Reporter::bind(people.allocate(flow)?),
                flagging::Target::bind(posts.allocate(flow)?),
            ))
        })
        .unwrap();
    let app = Flagging::new(FlagDetailsRow {
        target,
        stage: Stage::Open,
    });
    let reason = Reason("spam".into());
    let first = store
        .flow(1, 0, |flow| {
            app.flag(
                &mut state.tx(flow).unwrap(),
                reporter,
                target,
                reason.clone(),
            )
        })
        .unwrap();
    assert_eq!(
        store.flow(2, 0, |flow| {
            app.flag(
                &mut state.tx(flow).unwrap(),
                reporter,
                target,
                reason.clone(),
            )
        }),
        Err(Failure::Refused(FlagRefusal::AlreadyOpen))
    );
    let next = store
        .flow(3, 0, |flow| {
            let read = state.read_tx(flow).unwrap();
            let rows = app.open(&read);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].flag, first);
            assert_eq!(rows[0].target, target);
            assert_eq!(rows[0].reason, reason);

            let mut tx = state.tx(flow).unwrap();
            app.dismiss(&mut tx, first, Explanation("not spam".into()));
            app.flag(&mut tx, reporter, target, reason)
        })
        .unwrap();
    assert_ne!(next, first);
    store
        .flow(4, 0, |flow| {
            let read = state.read_tx(flow)?;
            let details = app.flag_details(&read, first);
            assert_eq!(details.target, target);
            assert_eq!(details.stage, Stage::Dismissed);
            assert_eq!(
                app.open(&read)
                    .iter()
                    .map(|row| row.flag)
                    .collect::<Vec<_>>(),
                [next]
            );

            app.uphold(&mut state.tx(flow)?, next);
            let read = state.read_tx(flow)?;
            assert_eq!(app.flag_details(&read, next).stage, Stage::Upheld);
            assert!(app.open(&read).is_empty());
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn sessioning_refreshes_the_same_session_and_retires_old_tokens() {
    use sessioning::{Actions, Queries, Sessioning};

    let mut store = Store::new().unwrap();
    let mut state = sessioning::State::new(&mut store).unwrap();
    let people = Origin::new(&mut store).unwrap();
    let Err(Failure::Fault(missing)) = store.startup(0, 0, |_| Ok::<_, Fault>(())) else {
        panic!("startup committed without Limits");
    };
    assert_eq!(missing.kind, FaultKind::Promise(Promise::Required));
    assert_eq!(missing.declaration, "Limits");
    let subject = store
        .startup(0, 0, |flow| {
            assert!(state.read_tx(flow)?.limits().get().is_none());
            let mut tx = state.tx(flow)?;
            let mut limits = tx.limits();
            if limits.try_get().is_none() {
                limits.set(sessioning::Limits {
                    session_lifetime: sessioning::values::Duration(30),
                });
            }
            Ok::<_, Fault>(sessioning::Subject::bind(people.allocate(flow)?))
        })
        .unwrap();
    let (token, id) = store
        .flow(10, 0, |flow| {
            let token = Sessioning.start(&mut state.tx(flow)?, subject);
            let read = state.read_tx(flow)?;
            assert_eq!(Sessioning.current(&read, token), Some(subject));
            let sessions = read.sessions();
            let id = sessions.find_by_token(&token).unwrap();
            assert_eq!(sessions.get(id).unwrap().expires_at().0, 40);
            Ok::<_, Fault>((token, id))
        })
        .unwrap();
    let refreshed = store
        .flow(11, 0, |flow| {
            let refreshed = Sessioning.refresh(&mut state.tx(flow)?, token);
            assert_ne!(refreshed, token);
            let read = state.read_tx(flow)?;
            assert_eq!(read.sessions().find_by_token(&refreshed), Some(id));
            assert_eq!(Sessioning.current(&read, token), None);
            assert_eq!(Sessioning.current(&read, refreshed), Some(subject));
            Ok::<_, Fault>(refreshed)
        })
        .unwrap();
    store
        .flow(12, 0, |flow| {
            Sessioning.end(&mut state.tx(flow)?, refreshed);
            let read = state.read_tx(flow)?;
            assert_eq!(Sessioning.current(&read, refreshed), None);
            assert!(!read.sessions().contains(id));
            Ok::<_, Fault>(())
        })
        .unwrap();
    let expiring = store
        .flow(12, 0, |flow| {
            Ok::<_, Fault>(Sessioning.start(&mut state.tx(flow)?, subject))
        })
        .unwrap();
    store
        .flow(42, 0, |flow| {
            let read = state.read_tx(flow)?;
            assert_eq!(Sessioning.current(&read, expiring), None);
            assert_eq!(Sessioning.current(&read, refreshed), None);
            Ok::<_, Fault>(())
        })
        .unwrap();
    let Err(Failure::Fault(fault)) = store.flow(43, 0, |flow| {
        assert!(state.tx(flow)?.limits().try_get().is_none());
        Ok::<_, Fault>(())
    }) else {
        panic!("try_get is only for startup")
    };
    assert_eq!(fault.kind, FaultKind::StartupOnly);
}
