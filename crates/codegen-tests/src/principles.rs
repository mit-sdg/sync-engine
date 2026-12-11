use engine::{Failure, Fault, Origin, Store};

use crate::{flagging, publishing, sessioning};

#[test]
fn publishing_keeps_the_time_only_while_published() {
    use publishing::{
        Actions, ArchiveRefusal, DraftRefusal, PublishRefusal, Publishing, Queries, Status,
    };

    let mut store = Store::new().unwrap();
    let state = publishing::State::new(&mut store).unwrap();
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
        Actions, DismissRefusal, FlagRefusal, Flagging, Queries, Stage, UpholdRefusal,
        values::{Explanation, Reason},
    };

    let mut store = Store::new().unwrap();
    let state = flagging::State::new(&mut store).unwrap();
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
    let app = Flagging;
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
            app.dismiss(&mut tx, first, Explanation("not spam".into()))
                .unwrap();
            app.flag(&mut tx, reporter, target, reason)
        })
        .unwrap();
    assert_ne!(next, first);
    assert_eq!(
        store.flow(4, 0, |flow| app.uphold(&mut state.tx(flow).unwrap(), first)),
        Err(Failure::Refused(UpholdRefusal::NotOpen))
    );
    assert_eq!(
        store.flow(4, 0, |flow| app.dismiss(
            &mut state.tx(flow).unwrap(),
            first,
            Explanation("still not spam".into())
        )),
        Err(Failure::Refused(DismissRefusal::NotOpen))
    );
    store
        .flow(4, 0, |flow| {
            let read = state.read_tx(flow)?;
            let details = app
                .flag_details(&read, read.flags().get(first).unwrap())
                .unwrap();
            assert_eq!(details.target, target);
            assert_eq!(details.stage, Stage::Dismissed);
            assert_eq!(
                app.open(&read)
                    .iter()
                    .map(|row| row.flag)
                    .collect::<Vec<_>>(),
                [next]
            );

            app.uphold(&mut state.tx(flow)?, next).unwrap();
            let read = state.read_tx(flow)?;
            assert_eq!(
                app.flag_details(&read, read.flags().get(next).unwrap())
                    .unwrap()
                    .stage,
                Stage::Upheld
            );
            assert!(app.open(&read).is_empty());
            Ok::<_, Fault>(())
        })
        .unwrap();
}

fn limits(lifetime: u64) -> sessioning::Limits {
    sessioning::Limits {
        session_lifetime: sessioning::values::Duration(lifetime),
    }
}

#[test]
fn a_required_singleton_is_readable_in_the_first_flow_and_rolls_back() {
    use sessioning::{Initial, State};

    let mut store = Store::new().unwrap();
    let state = State::new(&mut store, Initial { limits: limits(30) }).unwrap();
    assert_eq!(
        store.flow(0, 0, |flow| {
            assert_eq!(
                state
                    .read_tx(flow)
                    .unwrap()
                    .limits()
                    .get()
                    .session_lifetime()
                    .0,
                30
            );
            let mut tx = state.tx(flow).unwrap();
            assert_eq!(tx.limits().get().session_lifetime().0, 30);
            tx.limits().set(limits(15));
            assert_eq!(tx.limits().get().session_lifetime().0, 15);
            Err::<(), _>("refused")
        }),
        Err(Failure::Refused("refused"))
    );
    store
        .flow(0, 0, |flow| {
            assert_eq!(state.read_tx(flow)?.limits().get().session_lifetime().0, 30);
            state.tx(flow)?.limits().set(limits(60));
            assert_eq!(state.read_tx(flow)?.limits().get().session_lifetime().0, 60);
            Ok::<_, Fault>(())
        })
        .unwrap();
    assert_eq!(
        store.flow(0, 0, |flow| {
            state.tx(flow).unwrap().limits().set(limits(10));
            Err::<(), _>("refused")
        }),
        Err(Failure::Refused("refused"))
    );
    store
        .flow(0, 0, |flow| {
            assert_eq!(state.read_tx(flow)?.limits().get().session_lifetime().0, 60);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn sessioning_refreshes_the_same_session_and_retires_old_tokens() {
    use sessioning::{Actions, Initial, Queries, RefreshRefusal, Sessioning};

    let mut blocks = [[0x11; 32], [0x22; 32], [0x33; 32]].into_iter();
    let mut store = Store::with_entropy(move |bytes| {
        let block = blocks.next().ok_or(engine::EntropyUnavailable)?;
        if bytes.len() != block.len() {
            return Err(engine::EntropyUnavailable);
        }
        bytes.copy_from_slice(&block);
        Ok(())
    })
    .unwrap();
    let state = sessioning::State::new(&mut store, Initial { limits: limits(30) }).unwrap();
    let people = Origin::new(&mut store).unwrap();
    let subject = store
        .startup(0, 0, |flow| {
            Ok::<_, Fault>(sessioning::Subject::bind(people.allocate(flow)?))
        })
        .unwrap();
    let (token, id) = store
        .flow(10, 1, |flow| {
            let token = Sessioning.start(&mut state.tx(flow)?, subject);
            let read = state.read_tx(flow)?;
            assert_eq!(Sessioning.current(&read, token.clone()), Some(subject));
            let sessions = read.sessions();
            let id = sessions.find_by_token(&token).unwrap();
            assert_eq!(sessions.get(id).unwrap().expires_at().0, 40);
            Ok::<_, Fault>((token, id))
        })
        .unwrap();
    let refreshed = store
        .flow(11, 2, |flow| {
            let refreshed = Sessioning.refresh(&mut state.tx(flow).unwrap(), token.clone())?;
            assert_ne!(refreshed, token);
            let read = state.read_tx(flow).unwrap();
            assert_eq!(read.sessions().find_by_token(&refreshed), Some(id));
            assert_eq!(read.sessions().get(id).unwrap().expires_at().0, 40);
            assert_eq!(Sessioning.current(&read, token.clone()), None);
            assert_eq!(Sessioning.current(&read, refreshed.clone()), Some(subject));
            Ok::<_, RefreshRefusal>(refreshed)
        })
        .unwrap();
    assert_eq!(
        store.flow(12, 3, |flow| Sessioning
            .refresh(&mut state.tx(flow).unwrap(), token)),
        Err(Failure::Refused(RefreshRefusal::UnknownToken))
    );
    store
        .flow(12, 4, |flow| {
            Sessioning.end(&mut state.tx(flow)?, refreshed.clone());
            let read = state.read_tx(flow)?;
            assert_eq!(Sessioning.current(&read, refreshed.clone()), None);
            assert!(!read.sessions().contains(id));
            Ok::<_, Fault>(())
        })
        .unwrap();
    let expiring = store
        .flow(12, 5, |flow| {
            Ok::<_, Fault>(Sessioning.start(&mut state.tx(flow)?, subject))
        })
        .unwrap();
    store
        .flow(42, 6, |flow| {
            let read = state.read_tx(flow)?;
            assert_eq!(Sessioning.current(&read, expiring.clone()), None);
            assert_eq!(Sessioning.current(&read, refreshed), None);
            Ok::<_, Fault>(())
        })
        .unwrap();
    assert_eq!(
        store.flow(42, 7, |flow| Sessioning
            .refresh(&mut state.tx(flow).unwrap(), expiring)),
        Err(Failure::Refused(RefreshRefusal::Expired))
    );
}
