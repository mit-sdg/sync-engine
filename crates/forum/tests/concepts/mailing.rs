use engine::{Failure, FaultKind, Store, Time};
use forum::mailing::{
    Actions, EnqueueRefusal, Key, Mailing, MessageId, NormalizeRecipientRefusal, Queries, State,
    Tx,
    values::{Html, Recipient, Subject, Text},
};

use super::{outside, run};

fn enqueue(
    tx: &mut Tx<'_>,
    key: Key,
    to: &str,
    content: &str,
    at: u64,
) -> Result<MessageId, EnqueueRefusal> {
    Mailing.enqueue(
        tx,
        key,
        Recipient(to.into()),
        Subject(format!("Subject: {content}")),
        Text(content.into()),
        Html(format!("<p>{content}</p>")),
        Time(at),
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
        let first = enqueue(&mut tx, key, " Member@Example.edu ", "temporary", 1).unwrap();
        assert_eq!(
            enqueue(&mut tx, key, " Member@Example.edu ", "temporary", 1),
            Ok(first)
        );
        let read = state.read_tx(flow).unwrap();
        let pending = Mailing.get_pending(&read);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].recipient, Recipient("member@example.edu".into()));
        assert_eq!(Mailing.get_status(&read, first), Some(None));
        first
    });
    run(&mut store, 0, |flow| {
        assert_eq!(
            Mailing.mark_sent(&mut state.tx(flow).unwrap(), first, Time(8)),
            first
        );
        let read = state.read_tx(flow).unwrap();
        assert!(Mailing.get_pending(&read).is_empty());
        assert_eq!(Mailing.get_status(&read, first), Some(Some(Time(8))));
    });
    run(&mut store, 0, |flow| {
        assert_eq!(
            enqueue(
                &mut state.tx(flow).unwrap(),
                key,
                " New@Example.edu ",
                "latest",
                9
            ),
            Ok(first)
        );
        let read = state.read_tx(flow).unwrap();
        let pending = Mailing.get_pending(&read);
        assert_eq!(pending.len(), 1);
        let row = &pending[0];
        assert_eq!(
            (row.message, row.key, row.created_at),
            (first, key, Time(9))
        );
        assert_eq!(row.recipient, Recipient("new@example.edu".into()));
        assert_eq!(row.subject, Subject("Subject: latest".into()));
        assert_eq!(row.text, Text("latest".into()));
        assert_eq!(row.html, Html("<p>latest</p>".into()));
        assert_eq!(Mailing.get_status(&read, first), Some(None));
    });
}

#[test]
fn pending_is_sorted_by_the_latest_enqueue_time() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [first_key, second_key, third_key] = outside(&mut store).map(Key::bind);
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let first = enqueue(&mut tx, first_key, "one@example", "one", 5).unwrap();
        let second = enqueue(&mut tx, second_key, "two@example", "two", 10).unwrap();
        let third = enqueue(&mut tx, third_key, "three@example", "three", 3).unwrap();
        assert_eq!(
            enqueue(&mut tx, first_key, "one@example", "replaced", 10),
            Ok(first)
        );
        let read = state.read_tx(flow).unwrap();
        let pending: Vec<_> = Mailing
            .get_pending(&read)
            .into_iter()
            .map(|row| (row.message, row.created_at, row.text.0))
            .collect();
        assert_eq!(
            pending,
            [
                (third, Time(3), "three".into()),
                (first, Time(10), "replaced".into()),
                (second, Time(10), "two".into()),
            ]
        );
    });
}

#[test]
fn invalid_enqueue_does_not_replace_a_message() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [key] = outside(&mut store).map(Key::bind);
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let first = enqueue(&mut tx, key, "one@example", "original", 5).unwrap();
        Mailing.mark_sent(&mut tx, first, Time(8))
    });
    assert_eq!(
        store.flow(0, 0, |flow| enqueue(
            &mut state.tx(flow).unwrap(),
            key,
            "invalid",
            "replacement",
            9
        )),
        Err(Failure::Refused(EnqueueRefusal::MailRecipientInvalid))
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Mailing.get_pending(&read).is_empty());
        let first = read.messages().find_by_key(&key).unwrap();
        assert_eq!(Mailing.get_status(&read, first), Some(Some(Time(8))));
    });
}

#[test]
fn missing_message_has_no_status_and_mark_sent_faults_instead_of_refusing() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let other = State::new(&mut store).unwrap();
    let [key] = outside(&mut store).map(Key::bind);
    let id = run(&mut store, 0, |flow| {
        enqueue(&mut other.tx(flow).unwrap(), key, "one@example", "other", 5).unwrap()
    });
    let failure = store.flow(0, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Mailing.get_status(&read, id), None);
        Ok::<_, ()>(Mailing.mark_sent(&mut state.tx(flow).unwrap(), id, Time(8)))
    });
    assert!(
        matches!(failure, Err(Failure::Fault(fault)) if fault.kind == FaultKind::MissingMember)
    );
}
