use engine::{Reply, Time, wire::Wire};
use forum::{
    Computing,
    authenticating::values::{Email, Password, Username},
    generated::*,
    mailing::GetPendingRow,
    posting::values::Content,
    sessioning::values::Token,
};

const ORIGIN: &str = "https://commons.example";

fn app() -> App {
    let mut next = 0;
    forum::start(Computing::new(ORIGIN.into(), None), 1, 0, move |bytes| {
        next += 1;
        bytes.fill(next);
        Ok(())
    })
    .unwrap()
}

fn person(app: &mut App, name: &str) -> (AuthenticatingUserId, Token) {
    app.without_reactions(2, 0, |direct| {
        let user = direct.authenticating.register(
            Username(name.into()),
            Password("long-enough-secret".into()),
            Email(format!("{name}@example.test")),
        )?;
        Ok((user, direct.sessioning.start(user)?.session))
    })
    .unwrap()
}

fn answered<T>(reply: Reply<T, &'static str>) -> T {
    let Reply::Answered(answer) = reply else {
        panic!("expected a successful request");
    };
    answer
}

fn pending_mail(app: &mut App) -> Vec<GetPendingRow> {
    app.without_reactions(20, 0, |direct| Ok(direct.mailing.get_pending()))
        .unwrap()
}

#[test]
fn mail_names_the_event_and_discussion_and_links_to_the_notified_post() {
    let mut app = app();
    let (alice, alice_session) = person(&mut app, "alice");
    let (_, bob_session) = person(&mut app, "bob");
    let (_, carol_session) = person(&mut app, "carol");
    person(&mut app, "diana");

    let root = answered(app.create_thread(
        3,
        0,
        CreateThreadInput {
            session: alice_session.clone(),
            content: Content("# Study & planning\n\nROOT SECRET BODY".into()),
        },
    ));
    answered(app.subscribe(
        4,
        0,
        SubscribeInput {
            session: carol_session,
            target: root.conversation,
        },
    ));
    let reply = answered(app.reply_to_thread(
        5,
        0,
        ReplyToThreadInput {
            session: bob_session,
            parent: root.node,
            content: Content("REPLY SECRET BODY for @diana".into()),
        },
    ));
    answered(app.accept_answer(
        6,
        0,
        AcceptAnswerInput {
            session: alice_session.clone(),
            question: root.post,
            answer: reply.post,
        },
    ));

    let conversation = root.conversation.encode(app.wire());
    let post = reply.post.encode(app.wire());
    let url = format!(
        "{ORIGIN}/t/{}#post-{}",
        String::decode(&conversation, app.wire()).unwrap(),
        String::decode(&post, app.wire()).unwrap()
    );
    let mail = pending_mail(&mut app);
    assert_eq!(mail.len(), 4);
    for (recipient, event) in [
        ("alice", "New reply to your post"),
        ("bob", "Your answer was accepted"),
        ("carol", "New reply in a discussion you follow"),
        ("diana", "You were mentioned in a discussion"),
    ] {
        let message = mail
            .iter()
            .find(|mail| mail.recipient.0 == format!("{recipient}@example.test"))
            .unwrap();
        assert_eq!(message.subject.0, format!("{event}: Study & planning"));
        assert_eq!(
            message.text,
            format!(
                "{event}.\n\nDiscussion: Study & planning\n\nSign in to view the details:\n{url}"
            )
        );
        assert!(message.html.0.contains("Study &amp; planning"));
        assert!(message.html.0.contains(&format!("href=\"{url}\"")));
        assert!(!message.html.0.contains("SECRET BODY"));
    }

    app.without_reactions(7, 0, |direct| {
        direct.trashing.trash(root.post, alice, Time(7))
    })
    .unwrap();
    answered(app.reply_to_thread(
        8,
        0,
        ReplyToThreadInput {
            session: alice_session,
            parent: reply.node,
            content: Content("A reply to the surviving post".into()),
        },
    ));
    let mail = pending_mail(&mut app);
    assert_eq!(mail[4].subject.0, "New reply to your post: Discussion");
    assert!(!mail[4].text.contains("Study & planning"));
    assert!(!mail[4].html.0.contains("Study &amp; planning"));
}

#[test]
fn discussion_titles_use_only_the_opening_line_and_are_bounded() {
    let computing = Computing::new(ORIGIN.into(), None);
    let title = |text: &str| computing.notification_discussion_title(Some(Content(text.into())));
    assert_eq!(
        title("\n# Homework [planning](https://example.test)\n\nSECRET BODY"),
        "Homework planning"
    );
    assert_eq!(title(""), "(untitled)");
    assert_eq!(title(&"x".repeat(180)), format!("{}…", "x".repeat(159)));
    assert_eq!(computing.notification_discussion_title(None), "Discussion");
}
