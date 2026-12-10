use super::*;

#[test]
fn later_migration_keeps_request_answers_and_an_in_flight_mail_attempt() {
    use crate::generated::{
        AuthenticatingUserId, MailingMessageId, NotifyingNotificationId, PendingMailInput,
        StartOptions,
    };
    use crate::mailing::values::{Html, Recipient, Subject};
    use engine::{
        Reply, RequestEnd, RequestReply, TraceId,
        application::RequestKey,
        persistence::{
            Atom, ChangeSet, Field,
            migration::{Migration, Migrations, Result as MigrationResult, SchemaVersion, Step},
        },
        wire::{Wire, json, object},
    };

    fn retire_mail_note(m: &mut Migration<'_>) -> MigrationResult<()> {
        m.rows("Mailing.Messages", |old, new| {
            new.copy(
                old,
                [
                    "key",
                    "recipient",
                    "subject",
                    "text",
                    "html",
                    "createdAt",
                    "generation",
                    "attempts",
                    "stage",
                ],
            )?;
            old.drop("obsoleteNote")
        })
    }

    let directory = JournalDirectory::new("later-migration");
    fs::write(
        directory.0.join("log-1"),
        include_bytes!("../fixtures/pre-drivers-store/log-1"),
    )
    .unwrap();
    let mut app = start_journal_app(START, SEED, Arc::default(), Some(directory.open())).unwrap();
    let user =
        AuthenticatingUserId::decode(&Value::String("Authenticating.Users~1".into()), app.wire())
            .unwrap();
    let key = NotifyingNotificationId::decode(
        &Value::String("Notifying.Notifications~1".into()),
        app.wire(),
    )
    .unwrap();
    let id =
        MailingMessageId::decode(&Value::String("Mailing.Messages~1".into()), app.wire()).unwrap();
    let session = app
        .without_reactions(START + 1, SEED, |direct| {
            direct.mailing.claim(id)?;
            Ok(direct.sessioning.start(user)?.token)
        })
        .unwrap();
    let request = REQUESTS
        .iter()
        .find(|request| request.address == "/threads/create")
        .unwrap();
    let input = object(vec![
        ("session", session.encode(app.wire())),
        ("content", Value::String("Keep this answer".into())),
    ]);
    let bearer = format!("{START}.{:032x}", 1);
    let request_key =
        |now| RequestKey::parse(&bearer, now, 3_600_000, Some("session"), false).unwrap();
    let RequestReply::Fresh(Reply::Answered(answer)) =
        request.run_keyed(&mut app, (START + 2, SEED), &input, request_key(START + 2))
    else {
        panic!("expected a fresh keyed answer");
    };

    let attempted_at = START + 3;
    let generation = app
        .without_reactions(attempted_at, SEED, |direct| {
            let same = direct.mailing.enqueue(
                key,
                Recipient("mara@example.test".into()),
                Subject("Retry".into()),
                "retry".into(),
                Html("<p>retry</p>".into()),
            )?;
            assert_eq!(same, id);
            Ok(direct.mailing.claim(same)?.generation)
        })
        .unwrap();
    assert_eq!(generation.encode(app.wire()), Value::Integer(2));
    let mut snapshot = app.snapshot().unwrap();
    drop(app);
    let target = App::schema_description();
    let mut earlier = target.clone();
    earlier
        .blocks
        .iter_mut()
        .find(|block| block.name == "Mailing.Messages")
        .unwrap()
        .row
        .fields
        .push(Field {
            name: "obsoleteNote".into(),
            optional: true,
            atom: Atom::Value("Mailing.Text".into()),
            collection: None,
            pair: None,
            stages: vec![],
        });
    for change in &mut snapshot.state {
        if let Change::Row {
            block,
            value: Some(Value::Object(fields)),
            ..
        } = change
            && block == "Mailing.Messages"
        {
            fields.push(("obsoleteNote".into(), Value::String("Retired".into())));
        }
    }
    let mut journal = directory.open();
    let loaded = journal.load_state().unwrap().unwrap();
    journal
        .append(
            loaded.last_sequence + 1,
            &earlier,
            &ChangeSet {
                request: "earlier-release".into(),
                now: attempted_at,
                trace: TraceId(loaded.last_trace.0 + 1),
                changes: vec![],
            },
            Some(&snapshot),
        )
        .unwrap();
    journal.sync().unwrap();
    drop(journal);
    let prior = persistence::read_state(&directory.0).unwrap();
    let records = &prior.state.blocks["$requesting.records"];
    assert_eq!(records.rows.len(), 1);
    let messages = &prior.state.blocks["Mailing.Messages"];
    let earlier_json = earlier.to_json().unwrap();
    let target_json = target.to_json().unwrap();
    let steps = [Step {
        from: "0004",
        to: "0005",
        run: retire_mail_note,
    }];
    let migrations = Migrations::new(
        &[
            SchemaVersion {
                version: "0004",
                json: &earlier_json,
            },
            SchemaVersion {
                version: "0005",
                json: &target_json,
            },
        ],
        &steps,
        &target,
    )
    .unwrap();
    let now = attempted_at + 1;
    let copy = JournalDirectory::new("migration-oracle");
    let (journal, oracle) = file_oracle::Oracle::open(
        &directory.0,
        &copy.0,
        persistence::OpenMode::Existing,
        u64::MAX,
        crate::rebuild_snapshot,
    );
    let mut app = App::start(
        crate::initial(),
        crate::concepts(crate::Computing::new("http://localhost:8080".into(), None)),
        now,
        SEED,
        |_| Err(EntropyUnavailable),
        StartOptions {
            journal: Some(journal),
            migrations: Some(&migrations),
            ..Default::default()
        },
    )
    .unwrap();
    let RequestReply::Replayed(RequestEnd::Answer(replayed)) =
        request.run_keyed(&mut app, (now, SEED), &input, request_key(now))
    else {
        panic!("expected a replayed keyed answer");
    };
    assert_eq!(
        json::decode(replayed.as_bytes(), replayed.len()),
        Some(answer)
    );
    let id =
        MailingMessageId::decode(&Value::String("Mailing.Messages~1".into()), app.wire()).unwrap();
    let retry_at = attempted_at + 60_000;
    let pending = |now| match app.pending_mail(
        now,
        SEED,
        PendingMailInput {
            limit: crate::mailing::values::Count(10),
            after: None,
        },
    ) {
        Reply::Answered(answer) => answer.messages,
        other => panic!("expected pending mail, got {other:?}"),
    };
    assert!(!pending(retry_at - 1).contains(&id));
    assert!(pending(retry_at).contains(&id));
    oracle.check_tail(&app, &app.snapshot().unwrap());
    drop(app);
    let after = persistence::read_state(&directory.0).unwrap();
    assert_eq!(after.last_sequence, prior.last_sequence + 1);
    assert_eq!(after.state.schema, target);
    assert_eq!(&after.state.blocks["$requesting.records"], records);
    let old = &messages.rows["Mailing.Messages~1"];
    let new = &after.state.blocks["Mailing.Messages"].rows["Mailing.Messages~1"];
    for field in ["generation", "attempts", "stage"] {
        assert_eq!(old.required_field(field), new.required_field(field));
    }
    let stage = new.required_field("stage").unwrap();
    assert_eq!(
        stage.required_field("kind"),
        Ok(&Value::String("Attempting".into()))
    );
    assert_eq!(
        stage
            .required_field("fields")
            .unwrap()
            .required_field("attemptedAt"),
        Ok(&Value::Integer(attempted_at.into()))
    );
}

fn pre_relationship_shapes_store() -> JournalDirectory {
    let directory = JournalDirectory::new("relationship-shapes-migration");
    fs::write(
        directory.0.join("log-1"),
        include_bytes!("../fixtures/pre-relationship-shapes-store/log-1"),
    )
    .unwrap();
    directory
}

#[test]
fn migration_moves_ordered_tags_and_links_under_their_parameters() {
    use crate::generated::PostingPostId;
    use engine::{
        persistence::{ChangeSet, OrderEdit},
        wire::Wire,
    };

    let directory = pre_relationship_shapes_store();
    let before = persistence::read_state(&directory.0).unwrap();
    let tags = "Tagging.Tags";
    let first = "Tagging.Tags~1";
    let second = "Tagging.Tags~2";
    let mut journal = directory.open();
    journal.load_state().unwrap();
    journal
        .append(
            before.last_sequence + 1,
            &before.state.schema,
            &ChangeSet {
                request: "reorder tags".into(),
                now: before.committed_now,
                trace: engine::TraceId(before.last_trace.0 + 1),
                changes: vec![Change::OrderEdits {
                    block: tags.into(),
                    edits: vec![OrderEdit::Move {
                        id: second.into(),
                        before: Some(first.into()),
                    }],
                }],
            },
            None,
        )
        .unwrap();
    journal.sync().unwrap();
    drop(journal);
    let before = persistence::read_state(&directory.0).unwrap();
    for (block, deleted) in [
        ("Tagging.TagLists", "Tagging.TagLists~3"),
        ("Linking.LinkLists", "Linking.LinkLists~3"),
    ] {
        let lists = &before.state.blocks[block];
        assert_eq!(lists.counter, Some(3));
        assert_eq!(lists.rows.len(), 2);
        assert!(!lists.rows.contains_key(deleted));
    }

    {
        let copy = JournalDirectory::new("migration-oracle");
        let (journal, oracle) = file_oracle::Oracle::open(
            &directory.0,
            &copy.0,
            persistence::OpenMode::Existing,
            u64::MAX,
            crate::rebuild_snapshot,
        );
        let mut app = start_journal_app(START, SEED, Arc::default(), Some(journal)).unwrap();
        let [one, two, three] = [1, 2, 3].map(|n| {
            PostingPostId::decode(&Value::String(format!("Posting.Posts~{n}")), app.wire()).unwrap()
        });
        app.without_reactions(START, SEED, |direct| {
            let names = |rows: Vec<crate::tagging::GetTagsRow>| {
                rows.into_iter().map(|row| row.name.0).collect::<Vec<_>>()
            };
            assert_eq!(names(direct.tagging.get_tags(one)), ["second", "first"]);
            assert_eq!(names(direct.tagging.get_tags(two)), ["first"]);
            assert!(direct.tagging.get_tags(three).is_empty());
            assert_eq!(direct.linking.get_links(one), [three, two, three]);
            assert_eq!(direct.linking.get_links(two), [one, three]);
            assert!(direct.linking.get_links(three).is_empty());
            Ok(())
        })
        .unwrap();
        oracle.check_tail(&app, &app.snapshot().unwrap());
    }

    let after = persistence::read_state(&directory.0).unwrap();
    assert_eq!(after.state.schema, App::schema_description());
    for (old, new) in [
        ("Tagging.TagLists", "Tagging.Targets"),
        ("Linking.LinkLists", "Linking.Sources"),
    ] {
        assert!(!after.state.blocks.contains_key(old));
        let moved = &after.state.blocks[new];
        assert_eq!(moved.counter, None);
        assert_eq!(moved.order, None);
        assert!(
            moved
                .rows
                .keys()
                .map(String::as_str)
                .eq(["Posting.Posts~1", "Posting.Posts~2"])
        );
    }
    assert_eq!(
        after.state.blocks["Posting.Posts"].counter,
        before.state.blocks["Posting.Posts"].counter
    );
    let tag_order = Some(vec![second.to_owned(), first.to_owned()]);
    assert_eq!(before.state.blocks[tags].order, tag_order);
    assert_eq!(after.state.blocks[tags].order, tag_order);
    let app = start_journal_app(START, SEED, Arc::default(), Some(directory.open())).unwrap();
    drop(app);
    assert_eq!(persistence::read_state(&directory.0).unwrap(), after);
}
