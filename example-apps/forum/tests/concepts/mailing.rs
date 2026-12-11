use engine::{Failure, Store, Time};
use forum::mailing::{
    Actions, EnqueueRefusal, Key, Mailing, MessageId, MessageStage, NormalizeRecipientRefusal,
    Queries, State, Tx,
    values::{FailureReason, Html, Recipient, Subject},
};

use super::{outside, run};

fn enqueue(
    tx: &mut Tx<'_>,
    key: Key,
    to: &str,
    content: &str,
) -> Result<MessageId, EnqueueRefusal> {
    Mailing.enqueue(
        tx,
        key,
        Recipient(to.into()),
        Subject(format!("Subject: {content}")),
        content.into(),
        Html(format!("<p>{content}</p>")),
    )
}

#[test]
fn normalizes_valid_recipients_and_refuses_invalid_ones() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (input, normalized) in [
            (" Member@Example.edu ", "member@example.edu"),
            ("\u{feff}MÉMBER@EXAMPLE\u{00a0}", "mémber@example"),
            ("A\u{0085}B@C", "a\u{0085}b@c"),
        ] {
            assert_eq!(
                Mailing.normalize_recipient(&mut tx, Recipient(input.into())),
                Ok(Recipient(normalized.into()))
            );
        }
    });
    for invalid in [
        "not-an-address",
        "@example",
        "member@",
        "a@@b",
        "a b@c",
        "a\u{feff}b@c",
    ] {
        assert_eq!(
            store.flow(0, 0, |flow| Mailing.normalize_recipient(
                &mut state.tx(flow).unwrap(),
                Recipient(invalid.into())
            )),
            Err(Failure::Refused(
                NormalizeRecipientRefusal::MailRecipientInvalid
            ))
        );
    }
}

#[test]
fn keyed_enqueue_coalesces_and_requeues_after_mark_sent() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [key] = outside(&mut store).map(Key::bind);
    let first = run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let first = enqueue(&mut tx, key, " Member@Example.edu ", "temporary").unwrap();
        assert_eq!(
            enqueue(&mut tx, key, " Member@Example.edu ", "temporary"),
            Ok(first)
        );
        let read = state.read_tx(flow).unwrap();
        let pending = Mailing.get_pending(&read, forum::mailing::values::Count(100), None);
        assert_eq!(pending.len(), 1);
        assert_eq!(
            read.messages().get(pending[0]).unwrap().recipient(),
            &Recipient("member@example.edu".into())
        );
        assert_eq!(
            Mailing.get_status(&read, read.messages().get(first).unwrap()),
            Some(None)
        );
        first
    });
    run(&mut store, 8, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let attempt = Mailing.claim(&mut tx, first).unwrap();
        Mailing.mark_sent(&mut tx, first, attempt.generation);
        let read = state.read_tx(flow).unwrap();
        assert!(
            Mailing
                .get_pending(&read, forum::mailing::values::Count(100), None)
                .is_empty()
        );
        assert_eq!(
            Mailing.get_status(&read, read.messages().get(first).unwrap()),
            Some(Some(Time(8)))
        );
    });
    run(&mut store, 9, |flow| {
        assert_eq!(
            enqueue(
                &mut state.tx(flow).unwrap(),
                key,
                " New@Example.edu ",
                "latest"
            ),
            Ok(first)
        );
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Mailing.get_pending(&read, forum::mailing::values::Count(100), None),
            [first]
        );
        let messages = read.messages();
        let row = messages.get(first).unwrap();
        assert_eq!((row.key(), row.created_at()), (&key, &Time(9)));
        assert_eq!(row.recipient(), &Recipient("new@example.edu".into()));
        assert_eq!(row.subject(), &Subject("Subject: latest".into()));
        assert_eq!(row.text(), "latest");
        assert_eq!(row.html(), &Html("<p>latest</p>".into()));
        assert_eq!(
            Mailing.get_status(&read, read.messages().get(first).unwrap()),
            Some(None)
        );
    });
}

#[test]
fn pending_orders_by_enqueue_time_then_seq_order_across_pages() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [first_key, second_key, third_key] = outside(&mut store).map(Key::bind);
    let first = run(&mut store, 3, |flow| {
        enqueue(
            &mut state.tx(flow).unwrap(),
            first_key,
            "one@example",
            "one",
        )
        .unwrap()
    });
    let third = run(&mut store, 5, |flow| {
        enqueue(
            &mut state.tx(flow).unwrap(),
            third_key,
            "three@example",
            "three",
        )
        .unwrap()
    });
    run(&mut store, 10, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let second = enqueue(&mut tx, second_key, "two@example", "two").unwrap();
        assert_eq!(
            enqueue(&mut tx, first_key, "one@example", "replaced"),
            Ok(first)
        );
        let read = state.read_tx(flow).unwrap();
        assert!(
            Mailing
                .get_pending(&read, forum::mailing::values::Count(0), None)
                .is_empty()
        );
        assert_eq!(
            Mailing.get_pending(&read, forum::mailing::values::Count(2), None),
            [third, first]
        );
        assert_eq!(
            Mailing.get_pending(
                &read,
                forum::mailing::values::Count(2),
                read.messages().get(third)
            ),
            [first, second]
        );
        assert_eq!(
            Mailing.get_pending(
                &read,
                forum::mailing::values::Count(2),
                read.messages().get(first)
            ),
            [second]
        );
        assert!(
            Mailing
                .get_pending(
                    &read,
                    forum::mailing::values::Count(2),
                    read.messages().get(second)
                )
                .is_empty()
        );

        let mut tx = state.tx(flow).unwrap();
        assert!(tx.messages().move_before(second, first));
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Mailing.get_pending(
                &read,
                forum::mailing::values::Count(2),
                read.messages().get(third)
            ),
            [second, first]
        );
        assert_eq!(
            Mailing.get_pending(
                &read,
                forum::mailing::values::Count(2),
                read.messages().get(second)
            ),
            [first]
        );

        let mut tx = state.tx(flow).unwrap();
        let claim = Mailing.claim(&mut tx, second).unwrap();
        Mailing.mark_sent(&mut tx, second, claim.generation);
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Mailing.get_status(&read, read.messages().get(second).unwrap()),
            Some(Some(Time(10)))
        );
        assert_eq!(
            Mailing.get_pending(
                &read,
                forum::mailing::values::Count(2),
                read.messages().get(second)
            ),
            [first]
        );
    });
}

#[test]
fn invalid_enqueue_does_not_replace_a_message() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [key] = outside(&mut store).map(Key::bind);
    run(&mut store, 8, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let first = enqueue(&mut tx, key, "one@example", "original").unwrap();
        {
            let attempt = Mailing.claim(&mut tx, first).unwrap();
            Mailing.mark_sent(&mut tx, first, attempt.generation)
        }
    });
    assert_eq!(
        store.flow(0, 0, |flow| enqueue(
            &mut state.tx(flow).unwrap(),
            key,
            "invalid",
            "replacement"
        )),
        Err(Failure::Refused(EnqueueRefusal::MailRecipientInvalid))
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(
            Mailing
                .get_pending(&read, forum::mailing::values::Count(100), None)
                .is_empty()
        );
        let first = read.messages().find_by_key(&key).unwrap();
        assert_eq!(
            Mailing.get_status(&read, read.messages().get(first).unwrap()),
            Some(Some(Time(8)))
        );
    });
}

#[test]
fn a_report_for_a_missing_message_succeeds() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let other = State::new(&mut store).unwrap();
    let [key] = outside(&mut store).map(Key::bind);
    let id = run(&mut store, 0, |flow| {
        enqueue(&mut other.tx(flow).unwrap(), key, "one@example", "other").unwrap()
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(read.messages().get(id).is_none());
        Mailing.mark_sent(&mut state.tx(flow).unwrap(), id, 1);
    });
}

#[test]
fn reenqueue_replaces_attempting_and_failed_generations() {
    for failed in [false, true] {
        let mut store = Store::new().unwrap();
        let state = State::new(&mut store).unwrap();
        let [key] = outside(&mut store).map(Key::bind);
        run(&mut store, 10, |flow| {
            let mut tx = state.tx(flow).unwrap();
            let message = enqueue(&mut tx, key, "one@example", "old").unwrap();
            let old = Mailing.claim(&mut tx, message).unwrap();
            if failed {
                Mailing.mark_failed(
                    &mut tx,
                    message,
                    old.generation,
                    old.attempts,
                    FailureReason("busy".into()),
                );
            }
            assert_eq!(enqueue(&mut tx, key, "two@example", "new"), Ok(message));
            let current = Mailing.claim(&mut tx, message).unwrap();
            assert_eq!(
                (current.generation, current.attempts.0),
                (old.generation + 1, 1)
            );
            assert_eq!(current.text, "new");
            assert_eq!(current.recipient, Recipient("two@example".into()));

            Mailing.mark_sent(&mut tx, message, old.generation);
            Mailing.mark_failed(
                &mut tx,
                message,
                old.generation,
                old.attempts,
                FailureReason("late".into()),
            );
            let read = state.read_tx(flow).unwrap();
            assert!(matches!(
                read.messages().get(message).unwrap().stage(),
                MessageStage::Attempting {
                    attempted_at: Time(10)
                }
            ));
        });
    }
}

#[test]
fn acceptance_from_an_earlier_attempt_finishes_the_current_attempt() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [key] = outside(&mut store).map(Key::bind);
    let (message, earlier) = run(&mut store, 10, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let message = enqueue(&mut tx, key, "one@example", "accepted").unwrap();
        (message, Mailing.claim(&mut tx, message).unwrap())
    });
    run(&mut store, 60_010, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let newer = Mailing.claim(&mut tx, message).unwrap();
        assert_eq!(newer.generation, earlier.generation);
        assert_eq!(newer.attempts.0, earlier.attempts.0 + 1);
        Mailing.mark_sent(&mut tx, message, earlier.generation);
        Mailing.mark_failed(
            &mut tx,
            message,
            newer.generation,
            newer.attempts,
            FailureReason("late".into()),
        );
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Mailing.get_status(&read, read.messages().get(message).unwrap()),
            Some(Some(Time(60_010)))
        );
    });
}
