use engine::{Failure, Fault, FaultKind, Origin, Promise, Store};

use crate::{flagging, publishing, sessioning};

fn draft(tx: &mut publishing::Tx<'_, '_>, item: publishing::Item) {
    tx.items().set(
        item,
        publishing::ItemFields {
            status: publishing::ItemStatus::Draft,
        },
    );
}

/// `ItemStatus::Published` requires `published_at` in its constructor.
/// `Archived` has no such field, so changing stages drops the time.
fn publish(tx: &mut publishing::Tx<'_, '_>, item: publishing::Item) {
    let published_at = publishing::values::Time(tx.now());
    tx.items()
        .set_status(item, publishing::ItemStatus::Published { published_at });
}

fn archive(tx: &mut publishing::Tx<'_, '_>, item: publishing::Item) {
    tx.items()
        .set_status(item, publishing::ItemStatus::Archived);
}

#[test]
fn publishing_keeps_the_time_only_while_published() {
    let mut store = Store::new().unwrap();
    let mut state = publishing::State::new(&mut store).unwrap();
    let external = Origin::new(&mut store).unwrap();
    let item = store
        .startup(0, 0, |flow| {
            let item = publishing::external_item(external.allocate(flow));
            draft(&mut state.tx(flow)?, item);
            Ok::<_, Fault>(item)
        })
        .unwrap();
    store
        .flow(42, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(tx.items().published().next().is_none());
            publish(&mut tx, item);
            let items = tx.items();
            assert_eq!(items.published().collect::<Vec<_>>(), [item]);
            let publishing::ItemStatus::Published { published_at } =
                items.get(item).unwrap().status()
            else {
                panic!("publish left the item in the wrong stage");
            };
            assert_eq!(published_at.0, 42);
            Ok::<_, Fault>(())
        })
        .unwrap();
    store
        .flow(43, 0, |flow| {
            let mut tx = state.tx(flow)?;
            archive(&mut tx, item);
            let items = tx.items();
            assert!(items.published().next().is_none());
            assert!(matches!(
                items.get(item).unwrap().status(),
                publishing::ItemStatus::Archived
            ));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

fn flag(
    tx: &mut flagging::Tx<'_, '_>,
    reporter: flagging::Reporter,
    target: flagging::Target,
) -> flagging::FlagId {
    tx.flags().add(flagging::Flag {
        reporter,
        target,
        reason: flagging::values::Reason("spam".into()),
        stage: flagging::FlagStage::Open,
    })
}

fn dismiss(tx: &mut flagging::Tx<'_, '_>, id: flagging::FlagId) {
    tx.flags().set_stage(
        id,
        flagging::FlagStage::Dismissed {
            explanation: flagging::values::Explanation("not spam".into()),
        },
    );
}

#[test]
fn only_one_open_flag_per_reporter_and_target() {
    let mut store = Store::new().unwrap();
    let mut state = flagging::State::new(&mut store).unwrap();
    let people = Origin::new(&mut store).unwrap();
    let posts = Origin::new(&mut store).unwrap();
    let (reporter, target, first) = store
        .startup(0, 0, |flow| {
            let reporter = flagging::external_reporter(people.allocate(flow));
            let target = flagging::external_target(posts.allocate(flow));
            Ok::<_, Fault>((
                reporter,
                target,
                flag(&mut state.tx(flow)?, reporter, target),
            ))
        })
        .unwrap();

    let mut second = None;
    let result = store.flow(1, 0, |flow| {
        second = Some(flag(&mut state.tx(flow)?, reporter, target));
        Ok::<_, Fault>(())
    });
    let Err(Failure::Fault(fault)) = result else {
        panic!("duplicate flag committed")
    };
    assert_eq!(fault.kind, FaultKind::Promise(Promise::Unique));
    assert_eq!(fault.declaration, "Open Flags: unique reporter and target");
    assert_eq!(fault.members.len(), 2);

    store
        .flow(2, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert_eq!(tx.flags().iter().collect::<Vec<_>>(), [first]);
            assert_eq!(
                tx.flags()
                    .find_open_by_reporter_and_target(&reporter, &target),
                Some(first)
            );
            dismiss(&mut tx, first);
            let next = flag(&mut tx, reporter, target);
            assert_ne!(Some(next), second);
            assert_eq!(tx.flags().open().collect::<Vec<_>>(), [next]);
            assert_eq!(
                tx.flags()
                    .find_open_by_reporter_and_target(&reporter, &target),
                Some(next)
            );
            assert!(matches!(
                tx.flags().get(first).unwrap().stage(),
                flagging::FlagStage::Dismissed { .. }
            ));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

fn set_limits(tx: &mut sessioning::Tx<'_, '_>) {
    if tx.limits().try_get().is_none() {
        tx.limits().set(sessioning::Limits {
            session_lifetime: sessioning::values::Duration(30),
        });
    }
}

fn start(
    tx: &mut sessioning::Tx<'_, '_>,
    subject: sessioning::Subject,
    token: sessioning::values::Token,
) -> Result<sessioning::SessionId, Fault> {
    let lifetime = tx.limits().get()?.session_lifetime().0;
    let now = tx.now();
    Ok(tx.sessions().add(sessioning::Session {
        subject,
        token,
        started_at: sessioning::values::Time(now),
        expires_at: sessioning::values::Time(now + lifetime),
    }))
}

fn end(tx: &mut sessioning::Tx<'_, '_>, token: &sessioning::values::Token) {
    if let Some(id) = tx.sessions().find_by_token(token) {
        tx.sessions().remove(id);
    }
}

#[test]
fn startup_sets_limits_and_ending_a_session_retires_its_token() {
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
            set_limits(&mut state.tx(flow)?);
            Ok::<_, Fault>(sessioning::external_subject(people.allocate(flow)))
        })
        .unwrap();
    let token = sessioning::values::Token("deployment supplies credentials".into());
    let id = store
        .flow(10, 0, |flow| {
            start(&mut state.tx(flow)?, subject, token.clone())
        })
        .unwrap();
    store
        .flow(11, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert_eq!(tx.sessions().find_by_token(&token), Some(id));
            let sessions = tx.sessions();
            let row = sessions.get(id).unwrap();
            assert_eq!(*row.subject(), subject);
            assert_eq!(row.expires_at().0, 40);
            end(&mut tx, &token);
            Ok::<_, Fault>(())
        })
        .unwrap();
    store
        .flow(12, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(tx.sessions().find_by_token(&token).is_none());
            assert!(tx.sessions().get(id).is_none());
            Ok::<_, Fault>(())
        })
        .unwrap();
    let Err(Failure::Fault(fault)) = store.flow(13, 0, |flow| {
        assert!(state.tx(flow)?.limits().try_get().is_none());
        Ok::<_, Fault>(())
    }) else {
        panic!("try_get is only for startup")
    };
    assert_eq!(fault.kind, FaultKind::StartupOnly);
}
