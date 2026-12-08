use engine::{Reply, Time};
use forum::{
    Computing,
    authenticating::values::{Email, Password, Username},
    generated::*,
    notifying::values::Kind,
    posting::values::Content,
};

#[test]
fn notification_requests_check_both_the_subject_and_link() {
    let mut next = 0;
    let mut app = forum::start(
        Computing::new("https://commons.example".into(), None),
        1,
        0,
        move |bytes| {
            next += 1;
            bytes.fill(next);
            Ok(())
        },
    )
    .unwrap();
    let (user, session, hidden_post, hidden, visible, without_link) = app
        .without_reactions(2, 0, |direct| {
            let user = direct.authenticating.register(
                Username("mara".into()),
                Password("long-enough-secret".into()),
                Email("mara@example.test".into()),
            )?;
            let session = direct.sessioning.start(user)?.session;
            let public = direct
                .posting
                .create(user, Content("Public".into()), Time(2))?;
            let removed = direct
                .posting
                .create(user, Content("Trashed".into()), Time(2))?;
            let notify = |subject, link| {
                direct
                    .notifying
                    .notify(user, Kind("mention".into()), subject, link, Time(2))
            };
            let hidden = [
                notify(removed, Some(removed))?,
                notify(public, Some(removed))?,
                notify(removed, Some(public))?,
            ];
            let visible = notify(public, Some(public))?;
            let without_link = notify(public, None)?;
            direct.trashing.trash(removed, user, Time(2))?;
            Ok((user, session, removed, hidden, visible, without_link))
        })
        .unwrap();

    let list = ListNotificationsInput {
        session: session.clone(),
    };
    let inbox = ReadInboxInput {
        session: session.clone(),
    };
    let count = UnreadNotificationCountInput {
        session: session.clone(),
    };
    assert_eq!(
        answered(app.list_notifications(3, 0, list.clone()))
            .notifications
            .into_iter()
            .map(|row| row.notification)
            .collect::<Vec<_>>(),
        [without_link, visible]
    );
    assert_eq!(
        answered(app.read_inbox(3, 0, inbox))
            .notifications
            .into_iter()
            .map(|row| row.notification)
            .collect::<Vec<_>>(),
        [without_link, visible]
    );
    assert_eq!(
        answered(app.unread_notification_count(3, 0, count.clone())).count,
        2
    );

    for notification in hidden {
        assert!(matches!(
            app.mark_read(
                3,
                0,
                MarkReadInput {
                    session: session.clone(),
                    notification
                }
            ),
            Reply::Failed("NotificationNotFound")
        ));
        assert!(matches!(
            app.dismiss(
                3,
                0,
                DismissInput {
                    session: session.clone(),
                    notification
                }
            ),
            Reply::Failed("NotificationNotFound")
        ));
    }
    assert_eq!(
        answered(app.mark_read(
            3,
            0,
            MarkReadInput {
                session: session.clone(),
                notification: visible
            }
        ))
        .notification,
        visible
    );
    assert_eq!(
        answered(app.unread_notification_count(3, 0, count.clone())).count,
        1
    );
    assert_eq!(
        answered(app.mark_all_read(3, 0, MarkAllReadInput { session })).recipient,
        user
    );
    assert_eq!(
        answered(app.unread_notification_count(3, 0, count.clone())).count,
        0
    );

    app.without_reactions(4, 0, |direct| direct.trashing.restore(hidden_post))
        .unwrap();
    assert_eq!(
        answered(app.unread_notification_count(4, 0, count)).count,
        3
    );
    let notifications = answered(app.list_notifications(4, 0, list)).notifications;
    assert_eq!(notifications.len(), 5);
    assert!(
        notifications
            .iter()
            .all(|row| row.read == !hidden.contains(&row.notification))
    );
}

fn answered<T>(reply: Reply<T, &'static str>) -> T {
    match reply {
        Reply::Answered(answer) => answer,
        Reply::Failed(code) | Reply::CommittedError(code) => panic!("request failed: {code}"),
        Reply::Faulted(trace) => panic!("request faulted: {trace:?}"),
    }
}
