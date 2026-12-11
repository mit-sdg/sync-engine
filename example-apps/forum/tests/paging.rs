use engine::{
    Reply,
    wire::{Value, Wire},
};
use forum::{
    Computing,
    authenticating::values::{Count, Password, Username},
    generated::*,
    notifying::values::Kind,
    posting::values::Content,
};

fn forum() -> App {
    forum::start(Computing::new(String::new(), None), 1, 0, |bytes| {
        bytes.fill(2);
        Ok(())
    })
    .unwrap()
}

fn answered<T, E>(reply: Reply<T, E>) -> T {
    match reply {
        Reply::Answered(answer) => answer,
        _ => panic!("expected an answer"),
    }
}

#[test]
fn latest_pages_continue_past_hidden_rows_and_new_threads() {
    let mut app = forum();
    let (author, session) = app
        .without_reactions(2, 0, |direct| {
            let author = direct.authenticating.register(
                Username("writer".into()),
                Password("long-enough-secret".into()),
            )?;
            Ok((author, direct.sessioning.start(author)?.token))
        })
        .unwrap();
    let threads: Vec<_> = (0..6)
        .map(|n| {
            answered(app.create_thread(
                2,
                0,
                CreateThreadInput {
                    session: session.clone(),
                    content: Content(format!("Thread {n}")),
                },
            ))
        })
        .collect();
    app.without_reactions(2, 0, |direct| {
        direct.trashing.trash(threads[4].post, author)
    })
    .unwrap();
    let latest = |app: &App, limit, after| {
        answered(app.list_latest(5, 0, ListLatestInput { limit, after }))
            .conversations
            .into_iter()
            .map(|row| row.conversation)
            .collect::<Vec<_>>()
    };

    let first = latest(&app, Some(Count(2)), None);
    assert_eq!(first, [threads[5].conversation, threads[3].conversation]);
    let new = answered(app.create_thread(
        3,
        0,
        CreateThreadInput {
            session,
            content: Content("New thread".into()),
        },
    ));
    let middle = latest(&app, Some(Count(2)), first.last().copied());
    assert_eq!(middle, [threads[2].conversation, threads[1].conversation]);
    assert_eq!(
        latest(&app, Some(Count(2)), middle.last().copied()),
        [threads[0].conversation]
    );
    assert_eq!(
        latest(&app, None, first.last().copied()),
        [
            threads[2].conversation,
            threads[1].conversation,
            threads[0].conversation
        ]
    );
    let missing = ConversingConversationId::decode(
        &Value::String("Conversing.Conversations~999".into()),
        app.wire(),
    )
    .unwrap();
    assert!(latest(&app, Some(Count(2)), Some(missing)).is_empty());
    assert!(latest(&app, Some(Count(0)), None).is_empty());

    app.without_reactions(4, 0, |direct| {
        let reply = direct
            .posting
            .create(author, Content("A new reply".into()))?;
        direct.conversing.reply(reply, threads[0].node)?;
        Ok(())
    })
    .unwrap();
    let top = answered(app.list_activity(
        5,
        0,
        ListActivityInput {
            limit: Some(Count(3)),
        },
    ));
    assert_eq!(
        top.conversations
            .into_iter()
            .map(|row| row.conversation)
            .collect::<Vec<_>>(),
        [
            threads[0].conversation,
            new.conversation,
            threads[5].conversation
        ]
    );
    let activity = answered(app.list_activity(
        5,
        0,
        ListActivityInput {
            limit: Some(Count(4)),
        },
    ));
    assert_eq!(activity.conversations.len(), 4);
    assert_eq!(
        activity.conversations[3].conversation,
        threads[3].conversation
    );
    assert!(
        answered(app.list_activity(
            5,
            0,
            ListActivityInput {
                limit: Some(Count(0))
            }
        ))
        .conversations
        .is_empty()
    );
}

#[test]
fn inbox_pages_count_only_visible_notifications_for_the_recipient() {
    let mut app = forum();
    let (session, ids, other) = app
        .without_reactions(2, 0, |direct| {
            let user = direct.authenticating.register(
                Username("reader".into()),
                Password("long-enough-secret".into()),
            )?;
            let other = direct.authenticating.register(
                Username("other".into()),
                Password("long-enough-secret".into()),
            )?;
            let session = direct.sessioning.start(user)?.token;
            let post = direct.posting.create(other, Content("Public".into()))?;
            let hidden = direct.posting.create(other, Content("Hidden".into()))?;
            direct.trashing.trash(hidden, other)?;
            let mut ids = Vec::new();
            for link in [
                None,
                Some(post),
                Some(post),
                Some(hidden),
                Some(post),
                Some(post),
            ] {
                ids.push(
                    direct
                        .notifying
                        .notify(user, Kind("mention".into()), post, link)?,
                );
            }
            let other = direct
                .notifying
                .notify(other, Kind("mention".into()), post, None)?;
            Ok((session, ids, other))
        })
        .unwrap();
    let inbox = |limit, after| {
        answered(app.read_inbox(
            3,
            0,
            ReadInboxInput {
                session: session.clone(),
                limit,
                after,
            },
        ))
        .notifications
        .into_iter()
        .map(|row| row.notification)
        .collect::<Vec<_>>()
    };
    assert_eq!(inbox(None, None), [ids[5], ids[4], ids[2], ids[1], ids[0]]);
    assert_eq!(inbox(Some(Count(2)), None), [ids[5], ids[4]]);
    assert_eq!(inbox(Some(Count(2)), Some(ids[4])), [ids[2], ids[1]]);
    assert_eq!(inbox(Some(Count(2)), Some(ids[1])), [ids[0]]);
    let missing = NotifyingNotificationId::decode(
        &Value::String("Notifying.Notifications~999".into()),
        app.wire(),
    )
    .unwrap();
    assert!(inbox(Some(Count(2)), Some(missing)).is_empty());
    assert!(inbox(Some(Count(2)), Some(other)).is_empty());
    assert!(inbox(Some(Count(0)), None).is_empty());
}
