use engine::{Failure, Store, Time};
use forum::notifying::{
    Actions, DismissRefusal, Link, MarkReadRefusal, Notifying, Person, Queries, State, Subject,
    values::Kind,
};

use super::{outside, run};

fn setup() -> (Store, State, [Person; 2], [Subject; 3], [Link; 3]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let people = outside(&mut store).map(Person::bind);
    let subjects = outside(&mut store).map(Subject::bind);
    let links = outside(&mut store).map(Link::bind);
    (store, state, people, subjects, links)
}

fn kind(name: &str) -> Kind {
    Kind(name.into())
}

#[test]
fn notify_lands_unread_in_the_recipients_inbox() {
    let (mut store, state, [mara, noah], [post, ..], [link, ..]) = setup();
    let id = run(&mut store, 10, |flow| {
        Notifying.notify(
            &mut state.tx(flow).unwrap(),
            mara,
            kind("reply"),
            post,
            Some(link),
        )
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let inbox = Notifying.get_inbox(&read, mara, None);
        assert_eq!(inbox.len(), 1);
        let row = &inbox[0];
        assert_eq!(
            (
                row.notification,
                &row.kind,
                row.subject,
                row.link,
                row.created_at,
                row.read.0
            ),
            (id, &kind("reply"), post, Some(link), Time(10), false)
        );
        assert_eq!(Notifying.get_unread_count(&read, mara).0, 1);
        assert!(Notifying.get_inbox(&read, noah, None).is_empty());
    });
}

#[test]
fn get_notification_answers_subject_and_link_only_to_the_recipient() {
    let (mut store, state, [mara, noah], [post, ..], [link, ..]) = setup();
    run(&mut store, 0, |flow| {
        let id = Notifying.notify(
            &mut state.tx(flow).unwrap(),
            mara,
            kind("reply"),
            post,
            Some(link),
        );
        let read = state.read_tx(flow).unwrap();
        let row = Notifying
            .get_notification(&read, read.notifications().get(id).unwrap(), mara)
            .unwrap();
        assert_eq!((row.subject, row.link), (post, Some(link)));
        assert!(
            Notifying
                .get_notification(&read, read.notifications().get(id).unwrap(), noah)
                .is_none()
        );

        Notifying
            .dismiss(&mut state.tx(flow).unwrap(), id, mara)
            .unwrap();
        let read = state.read_tx(flow).unwrap();
        assert!(read.notifications().get(id).is_none());
    });
}

#[test]
fn mark_read_keeps_the_notification_and_drops_the_unread_count() {
    let (mut store, state, [mara, _], [post, ..], _) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let id = Notifying.notify(&mut tx, mara, kind("reply"), post, None);
        assert_eq!(Notifying.mark_read(&mut tx, id, mara), Ok(()));
        assert_eq!(Notifying.mark_read(&mut tx, id, mara), Ok(()));
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let inbox = Notifying.get_inbox(&read, mara, None);
        assert_eq!(inbox.len(), 1);
        assert!(inbox[0].read.0);
        assert!(inbox[0].link.is_none());
        assert_eq!(Notifying.get_unread_count(&read, mara).0, 0);
    });
}

#[test]
fn another_recipients_notification_is_hidden_as_not_found() {
    let (mut store, state, [mara, noah], [post, ..], _) = setup();
    let id = run(&mut store, 0, |flow| {
        Notifying.notify(
            &mut state.tx(flow).unwrap(),
            mara,
            kind("reply"),
            post,
            None,
        )
    });
    assert_eq!(
        store.flow(0, 0, |flow| Notifying.mark_read(
            &mut state.tx(flow).unwrap(),
            id,
            noah
        )),
        Err(Failure::Refused(MarkReadRefusal::NotificationNotFound))
    );
    assert_eq!(
        store.flow(0, 0, |flow| Notifying.dismiss(
            &mut state.tx(flow).unwrap(),
            id,
            noah
        )),
        Err(Failure::Refused(DismissRefusal::NotificationNotFound))
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Notifying.get_unread_count(&read, mara).0, 1);
        assert_eq!(Notifying.get_inbox(&read, mara, None)[0].notification, id);
    });
}

#[test]
fn mark_all_read_only_affects_the_recipient_and_is_idempotent() {
    let (mut store, state, [mara, noah], [first, second, third], _) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Notifying.notify(&mut tx, mara, kind("reply"), first, None);
        Notifying.notify(&mut tx, mara, kind("mention"), second, None);
        Notifying.notify(&mut tx, noah, kind("reply"), third, None);
    });
    for _ in 0..2 {
        run(&mut store, 0, |flow| {
            Notifying.mark_all_read(&mut state.tx(flow).unwrap(), mara);
            let read = state.read_tx(flow).unwrap();
            assert_eq!(Notifying.get_unread_count(&read, mara).0, 0);
            assert_eq!(Notifying.get_unread_count(&read, noah).0, 1);
            assert_eq!(Notifying.get_inbox(&read, mara, None).len(), 2);
        });
    }
}

#[test]
fn dismiss_removes_the_notification_and_a_second_dismissal_finds_nothing() {
    let (mut store, state, [mara, _], [post, ..], _) = setup();
    let id = run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let id = Notifying.notify(&mut tx, mara, kind("reply"), post, None);
        assert_eq!(Notifying.dismiss(&mut tx, id, mara), Ok(()));
        id
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Notifying.get_inbox(&read, mara, None).is_empty());
        assert!(!read.notifications().contains(id));
        assert!(!read.unread_notifications().contains(id));
    });
    assert_eq!(
        store.flow(0, 0, |flow| Notifying.dismiss(
            &mut state.tx(flow).unwrap(),
            id,
            mara
        )),
        Err(Failure::Refused(DismissRefusal::NotificationNotFound))
    );
}

#[test]
fn inbox_is_newest_first_then_latest_arrival_first() {
    let (mut store, state, [mara, _], [first, second, third], [link, ..]) = setup();
    let [four, one, two, three] = [
        (5, "accepted", third, None),
        (10, "reply", first, Some(link)),
        (20, "mention", second, None),
        (20, "reply", third, None),
    ]
    .map(|(now, kind_name, subject, link)| {
        run(&mut store, now, |flow| {
            Notifying.notify(
                &mut state.tx(flow).unwrap(),
                mara,
                kind(kind_name),
                subject,
                link,
            )
        })
    });
    run(&mut store, 20, |flow| {
        let read = state.read_tx(flow).unwrap();
        let ids: Vec<_> = Notifying
            .get_inbox(&read, mara, None)
            .into_iter()
            .map(|row| row.notification)
            .collect();
        assert_eq!(ids, [three, two, one, four]);
    });
}

#[test]
fn unread_count_always_answers_including_zero() {
    let (mut store, state, [mara, _], [first, second, ..], _) = setup();
    run(&mut store, 0, |flow| {
        assert_eq!(
            Notifying
                .get_unread_count(&state.read_tx(flow).unwrap(), mara)
                .0,
            0
        );
        let mut tx = state.tx(flow).unwrap();
        Notifying.notify(&mut tx, mara, kind("reply"), first, None);
        Notifying.notify(&mut tx, mara, kind("mention"), second, None);
        assert_eq!(
            Notifying
                .get_unread_count(&state.read_tx(flow).unwrap(), mara)
                .0,
            2
        );
    });
}

#[test]
fn has_for_checks_both_recipient_and_subject() {
    let (mut store, state, [mara, noah], [first, second, third], _) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Notifying.notify(&mut tx, mara, kind("mention"), first, None);
        let id = Notifying.notify(&mut tx, noah, kind("mention"), third, None);
        Notifying.dismiss(&mut tx, id, noah).unwrap();
        let read = state.read_tx(flow).unwrap();
        assert!(Notifying.has_for(&read, mara, first).0);
        assert!(!Notifying.has_for(&read, mara, second).0);
        assert!(!Notifying.has_for(&read, noah, first).0);
        assert!(!Notifying.has_for(&read, noah, third).0);
    });
}

#[test]
fn clear_subject_reaches_all_recipients_and_is_idempotent() {
    let (mut store, state, [mara, noah], [first, second, ..], _) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Notifying.notify(&mut tx, mara, kind("reply"), first, None);
        Notifying.notify(&mut tx, noah, kind("mention"), first, None);
        Notifying.notify(&mut tx, mara, kind("reply"), second, None);
        for _ in 0..2 {
            Notifying.clear_subject(&mut state.tx(flow).unwrap(), first);
            let read = state.read_tx(flow).unwrap();
            assert!(!Notifying.has_for(&read, mara, first).0);
            assert!(!Notifying.has_for(&read, noah, first).0);
            assert!(Notifying.has_for(&read, mara, second).0);
            assert_eq!(Notifying.get_unread_count(&read, mara).0, 1);
            assert_eq!(Notifying.get_unread_count(&read, noah).0, 0);
        }
    });
}
