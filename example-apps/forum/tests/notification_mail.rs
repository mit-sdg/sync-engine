use engine::{Failure, Reply, wire::Wire};
use forum::{
    Computing,
    authenticating::values::{Password, Username},
    generated::*,
    mailing::ClaimOutput,
    notifying::values::Kind,
    posting::values::Content,
    profiling::values::{DisplayName, Email},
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
        let user = direct
            .authenticating
            .register(Username(name.into()), Password("long-enough-secret".into()))?;
        direct.profiling.create_profile(
            user,
            DisplayName(String::new()),
            Email(format!("{name}@example.test")),
        )?;
        Ok((user, direct.sessioning.start(user)?.token))
    })
    .unwrap()
}

fn answered<T>(reply: Reply<T, &'static str>) -> T {
    let Reply::Answered(answer) = reply else {
        panic!("expected a successful request");
    };
    answer
}

fn pending_mail(app: &mut App) -> Vec<(MailingMessageId, ClaimOutput)> {
    let pending = answered(app.pending_mail(
        20,
        0,
        PendingMailInput {
            limit: forum::mailing::values::Count(100),
            after: None,
        },
    ));
    let mut claims = Vec::new();
    let inspection = app.without_reactions(20, 0, |direct| {
        for message in pending.messages {
            claims.push((message, direct.mailing.claim(message)?));
        }
        Err::<(), _>("InspectMail")
    });
    assert_eq!(inspection, Err(Failure::Refused("InspectMail")));
    claims
}

#[test]
fn mail_names_the_author_and_includes_only_the_notified_post() {
    let mut app = app();
    let (alice, alice_session) = person(&mut app, "alice");
    let (bob, bob_session) = person(&mut app, "bob");
    let (_, carol_session) = person(&mut app, "carol");
    person(&mut app, "diana");
    app.without_reactions(2, 0, |direct| {
        direct
            .profiling
            .set_display_name(bob, DisplayName(" Bob Lecturer ".into()))
    })
    .unwrap();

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
            session: bob_session.clone(),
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
        let (_, message) = mail
            .iter()
            .find(|(_, mail)| mail.recipient.0 == format!("{recipient}@example.test"))
            .unwrap();
        assert_eq!(message.subject.0, format!("{event}: Study & planning"));
        assert_eq!(
            message.text,
            format!(
                "{event}.\nAuthor: Bob Lecturer (@bob)\n\nDiscussion: Study & planning\n\nREPLY SECRET BODY for @diana\n\nView in Commons:\n{url}"
            )
        );
        assert!(message.html.0.contains("Study &amp; planning"));
        assert!(message.html.0.contains(&format!("href=\"{url}\"")));
        assert!(message.html.0.contains("Bob Lecturer (@bob)"));
        assert!(message.html.0.contains("REPLY SECRET BODY for @diana"));
        assert!(!message.html.0.contains("ROOT SECRET BODY"));
        assert!(!message.text.contains("bob@example.test"));
        assert!(!message.html.0.contains("bob@example.test"));
    }

    answered(app.edit_post(
        7,
        0,
        EditPostInput {
            session: bob_session,
            post: reply.post,
            content: Content("Edited reply".into()),
        },
    ));
    let after_edit = pending_mail(&mut app);
    assert_eq!(after_edit.len(), mail.len());
    for ((original_id, original), (saved_id, saved)) in mail.iter().zip(after_edit) {
        assert_eq!(*original_id, saved_id);
        assert_eq!(original.text, saved.text);
        assert_eq!(original.html, saved.html);
    }

    app.without_reactions(8, 0, |direct| direct.trashing.trash(root.post, alice))
        .unwrap();
    answered(app.reply_to_thread(
        9,
        0,
        ReplyToThreadInput {
            session: alice_session,
            parent: reply.node,
            content: Content("A reply to the surviving post".into()),
        },
    ));
    let mail = pending_mail(&mut app);
    assert_eq!(mail[4].1.subject.0, "New reply to your post: Discussion");
    assert!(mail[4].1.text.contains("Author: @alice"));
    assert!(mail[4].1.html.0.contains("Author: <strong>@alice</strong>"));
    assert!(!mail[4].1.text.contains("Study & planning"));
    assert!(!mail[4].1.html.0.contains("Study &amp; planning"));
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

#[test]
fn the_full_message_keeps_line_breaks_and_literal_markup_in_email() {
    let computing = Computing::new(ORIGIN.into(), None);
    let kind = Kind("reply".into());
    let title = "Homework planning".to_owned();
    let url = format!("{ORIGIN}/t/123#post-456");
    let username = Username("alice".into());
    let author = computing.notification_mail_author(
        username.clone(),
        Some(DisplayName("Alice <A> & Bob".into())),
    );
    let long_message = "Full message. ".repeat(100);
    let content = Content(format!(
        "First line\r\nSecond line\r\n\r\nA <b>literal HTML example</b>. **Plain Markdown**\n\n{long_message}"
    ));
    let text = computing.notification_mail_text(
        kind.clone(),
        title.clone(),
        url.clone(),
        author.clone(),
        content.clone(),
    );
    assert!(text.contains("Author: Alice <A> & Bob (@alice)"));
    assert!(text.contains(&content.0));

    let html = computing
        .notification_mail_html(kind, title, url.clone(), author, content)
        .0;
    assert!(html.contains("Alice &lt;A&gt; &amp; Bob (@alice)"));
    assert!(html.contains("<p>First line<br>Second line</p>"));
    assert!(html.contains("&lt;b&gt;literal HTML example&lt;/b&gt;. **Plain Markdown**"));
    assert!(!html.contains("<b>"));
    assert!(html.contains(&long_message));
    assert!(html.contains(&url));

    assert_eq!(
        computing.notification_mail_author(username.clone(), None),
        "@alice"
    );
    assert_eq!(
        computing.notification_mail_author(username, Some(DisplayName("  ".into()))),
        "@alice"
    );
}
