use engine::{
    Reply, Time,
    wire::{Value, Wire},
};
use forum::{generated::*, *};

fn app() -> App {
    forum::start(Computing::new(String::new(), None), 1, 0, |bytes| {
        bytes.fill(2);
        Ok(())
    })
    .unwrap()
}

#[test]
fn generated_startup_and_user_reference_computation_use_the_apps_origins() {
    let mut app = app();
    let Reply::Answered(forum) = app.the_forum(2, 0, TheForumInput {}) else {
        panic!("startup should establish the forum")
    };
    assert_eq!(
        forum.forum.encode(app.wire()),
        Value::String("Hosting.Forums~1".into())
    );
    let user = app
        .without_reactions(3, 0, |d| {
            d.authenticating.register(
                authenticating::values::Username("Elena".into()),
                authenticating::values::Password("long-enough-secret".into()),
            )
        })
        .unwrap();
    let raw = app.wire().encode_identity(user.into());
    for reference in [raw, Value::String("Elena".into())] {
        let value = Value::Object(vec![("ref".into(), reference)]);
        let Some(Reply::Answered(answer)) = app.dispatch("/users/resolve", 4, 0, &value) else {
            panic!("expected the user")
        };
        assert_eq!(
            answer.required_field("user").unwrap(),
            &app.wire().encode_identity(user.into())
        );
    }
    let value = Value::Object(vec![(
        "ref".into(),
        Value::String("Authenticating.Users~999".into()),
    )]);
    let Some(Reply::Answered(answer)) = app.dispatch("/users/resolve", 4, 0, &value) else {
        panic!("a missing user is a normal result")
    };
    assert_eq!(answer.required_field("user").unwrap(), &Value::Null);

    let target = app
        .without_reactions(5, 0, |d| {
            d.posting
                .create(user, posting::values::Content("target".into()))
        })
        .unwrap();
    let Value::String(target_wire) = app.wire().encode_identity(target.into()) else {
        panic!("expected target origin")
    };
    let found = Computations::linked_posts(
        &Computing::new(String::new(), None),
        app.wire(),
        posting::values::Content(format!(
            "[[{target_wire}]] [[Authenticating.Users~1]] [[Posting.Posts/1]] [[{target_wire}]]"
        )),
    );
    assert_eq!(found.len(), 2);
    assert!(found.into_iter().all(|post| post == target));
}

#[test]
fn derived_links_drop_nonmembers_and_keep_repeated_current_posts() {
    let mut app = app();
    let (token, target) = app
        .without_reactions(10, 0, |d| {
            let user = d.authenticating.register(
                authenticating::values::Username("links".into()),
                authenticating::values::Password("long-enough-secret".into()),
            )?;
            let session = d.sessioning.start(user)?;
            let target = d
                .posting
                .create(user, posting::values::Content("target".into()))?;
            Ok((session.token, target))
        })
        .unwrap();
    let Value::String(target_wire) = app.wire().encode_identity(target.into()) else {
        panic!("expected target")
    };
    let content = posting::values::Content(format!(
        "[[{target_wire}]] [[Posting.Posts~999]] [[{target_wire}]]"
    ));
    let Reply::Answered(answer) = app.create_thread(
        11,
        0,
        CreateThreadInput {
            session: token,
            content,
        },
    ) else {
        panic!("thread with valid and missing links should commit")
    };
    let actual = app
        .without_reactions(12, 0, |d| Ok(d.linking.get_links(answer.post)))
        .unwrap();
    assert_eq!(actual, [target; 2]);
}

#[test]
fn request_wire_shapes_match_the_snapshot() {
    use std::{fmt::Write, fs, path::Path};

    let mut snapshot = String::new();
    for address in ["/posts/edit", "/threads/forItem"] {
        let request = REQUESTS
            .iter()
            .find(|request| request.address == address)
            .unwrap();
        writeln!(
            snapshot,
            "{} at {}\n  errors: {:?}\n  input: {:?}\n  answer: {:?}\n  writes: {}",
            request.name,
            request.address,
            request.errors,
            request.input,
            request.answer,
            request.writes(),
        )
        .unwrap();
    }
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/request-shapes.txt");
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(expected, snapshot).unwrap();
    } else {
        assert_eq!(snapshot, fs::read_to_string(expected).unwrap());
    }
}

const _: fn() = || {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<App>();
};

#[test]
fn thread_creation_stamps_the_post_conversation_and_revision_with_request_time() {
    let mut app = app();
    let token = app
        .without_reactions(20, 0, |direct| {
            let user = direct.authenticating.register(
                authenticating::values::Username("author".into()),
                authenticating::values::Password("long-enough-secret".into()),
            )?;
            Ok(direct.sessioning.start(user)?.token)
        })
        .unwrap();
    let Reply::Answered(thread) = app.create_thread(
        19,
        0,
        CreateThreadInput {
            session: token,
            content: posting::values::Content("A new thread".into()),
        },
    ) else {
        panic!("thread creation must commit");
    };

    let times = app
        .without_reactions(21, 0, |direct| {
            let post = direct.posting.get_post(thread.post).unwrap();
            let conversation = direct
                .conversing
                .get_conversations(None)
                .into_iter()
                .find(|row| {
                    engine::Ref::from(row.conversation) == engine::Ref::from(thread.conversation)
                })
                .unwrap();
            let revision = direct.revising.get_latest(thread.post).unwrap();
            Ok([post.created_at, conversation.created_at, revision.saved_at])
        })
        .unwrap();
    assert_eq!(times, [Time(20); 3]);
}
