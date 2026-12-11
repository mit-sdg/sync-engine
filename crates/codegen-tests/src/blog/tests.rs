use super::*;
use crate::{accounting, categorizing, flagging, posting, publishing, sessioning};
use engine::{
    FaultKind, Promise, Reply, Time,
    wire::{Value, Wire},
};
use serde_json::json;

fn app() -> App {
    app_with_aliases(&[])
}

fn app_with_aliases(origins: &[OriginAlias<'_>]) -> App {
    start(
        Aliases {
            origins,
            stored: &[],
        },
        None,
    )
    .unwrap()
}

fn start(
    aliases: Aliases<'_>,
    journal: Option<Box<dyn engine::persistence::Journal>>,
) -> Result<App, engine::Fault> {
    let mut counter = 0_u8;
    App::start(
        Initial {
            sessioning: sessioning::Initial {
                limits: sessioning::Limits {
                    session_lifetime: sessioning::values::Duration(100),
                },
            },
        },
        Concepts {
            accounting: accounting::Accounting,
            posting: posting::Posting,
            announcements: posting::Posting,
            publishing: publishing::Publishing,
            flagging: flagging::Flagging,
            sessioning: sessioning::Sessioning,
            topics: categorizing::Categorizing,
            computing: crate::Computing,
        },
        10,
        3,
        move |bytes| {
            counter += 1;
            bytes.fill(counter);
            Ok(())
        },
        StartOptions {
            journal,
            aliases,
            ..Default::default()
        },
    )
}

fn answered<T>(reply: Reply<T, &'static str>) -> T {
    match reply {
        Reply::Answered(answer) => answer,
        Reply::Failed(code) | Reply::CommittedError(code) => panic!("unexpected reply {code}"),
        Reply::Faulted(id) => panic!("unexpected fault {id:?}"),
    }
}

fn register(app: &mut App, name: &str) -> AccountingUserId {
    answered(app.register(
        11,
        3,
        RegisterInput {
            name: accounting::values::Name(name.into()),
        },
    ))
    .user
}

fn create(app: &mut App, author: AccountingUserId, body: &str) -> PostingPostId {
    answered(app.create_post(
        12,
        3,
        CreatePostInput {
            author,
            body: posting::values::Body(body.into()),
        },
    ))
    .post
}

fn topic(app: &mut App, name: &str) -> TopicsCategoryId {
    app.topic_names(12)
        .unwrap()
        .into_iter()
        .find(|row| row.name.0 == name)
        .unwrap()
        .category
}

#[test]
fn instances_have_separate_state_wire_kinds_and_triggers() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let announcement = answered(app.create_announcement(
        12,
        3,
        CreateAnnouncementInput {
            author,
            body: posting::values::Body("Announcement".into()),
        },
    ))
    .post;
    let post = create(&mut app, author, "Post");
    let announcement_wire = announcement.encode(app.wire());
    let post_wire = post.encode(app.wire());
    assert_eq!(
        announcement_wire,
        Value::String("Announcements.Posts~1".into())
    );
    assert_eq!(post_wire, Value::String("Posting.Posts~1".into()));
    assert_eq!(app.all_announcements(12).unwrap()[0].post, announcement);
    assert!(app.is_draft(12, post).unwrap());
    assert_eq!(
        PostingPostId::decode(&announcement_wire, app.wire()),
        Err(engine::wire::BadInput::WrongIdentityKind)
    );
    assert_eq!(
        app.pending_after()
            .unwrap()
            .iter()
            .map(AfterRun::reaction)
            .collect::<Vec<_>>(),
        [
            "AfterZFails",
            "AfterZZContinues",
            "ParentRecordsLabel",
            "ChildRemovesLabel"
        ]
    );
}

#[test]
fn refusal_rolls_back_only_the_calls_writes_and_the_handler_answers() {
    let mut app = app();
    let first = register(&mut app, "ari");
    assert_eq!(register(&mut app, "ari"), first);
    let other = register(&mut app, "bea");
    assert_eq!(
        other.encode(app.wire()),
        Value::String("Accounting.Users~3".into())
    );
}

#[test]
fn commit_fault_overrides_commit_error_and_restores_the_row() {
    let mut app = app();
    let category = topic(&mut app, "Other");
    let Reply::Faulted(trace) = app.rename_and_reject(12, 3, RenameAndRejectInput { category })
    else {
        panic!("expected the unique promise to fault");
    };
    assert_eq!(
        app.trace(trace).unwrap().kind,
        FaultKind::Promise(Promise::Unique)
    );
    assert_eq!(topic(&mut app, "Other"), category);
}

#[test]
fn successful_commit_error_keeps_pending_runs_and_fail_discards_them() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let body = posting::values::Body("a post".into());
    assert_eq!(
        app.discard_after_enqueue(
            12,
            3,
            DiscardAfterEnqueueInput {
                author,
                body: body.clone()
            }
        ),
        Reply::Failed("DeliberateRejection")
    );
    assert!(app.pending_after().unwrap().is_empty());
    assert_eq!(
        app.reject_after_enqueue(13, 3, RejectAfterEnqueueInput { author, body }),
        Reply::CommittedError("DeliberateRejection")
    );
    assert_eq!(app.pending_after().unwrap().len(), 4);
}

#[test]
fn after_payloads_are_versioned_and_drained_in_call_order() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "First");
    let pending = app.pending_after().unwrap();
    assert!(matches!(pending[2], AfterRun::ParentRecordsLabel { post: id } if id == post));
    let payload = pending[2].encode(app.wire());
    assert_eq!(payload.field("version").unwrap(), Some(&Value::Integer(1)));
    assert_eq!(
        payload.field("reaction").unwrap(),
        Some(&Value::String("ParentRecordsLabel".into()))
    );
    assert_eq!(AfterRun::decode(&payload, app.wire()).unwrap(), pending[2]);
    let outcomes = app.run_after(22, 3);
    assert_eq!(
        outcomes,
        [
            "AfterZFails",
            "AfterZZContinues",
            "ParentRecordsLabel",
            "ChildRemovesLabel"
        ]
        .map(|reaction| AfterOutcome::Done {
            reaction,
            watermark: 0
        })
    );
    assert!(app.categories_for(22, post).unwrap().is_empty());
    assert!(app.pending_after().unwrap().is_empty());
    assert!(app.run_after(23, 3).is_empty());
}

#[test]
fn a_failed_after_run_is_archived_and_the_next_run_commits() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "fail after");
    let outcomes = app.run_after(22, 3);
    let [
        AfterOutcome::Failed {
            reaction: "AfterZFails",
            trace,
            now: 22,
            seed: 3,
            watermark: 0,
        },
        AfterOutcome::Done {
            reaction: "AfterZZContinues",
            watermark: 0,
        },
        ..,
    ] = outcomes.as_slice()
    else {
        panic!("{outcomes:?}");
    };
    let failed = app.failed_after().unwrap();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].reaction, "AfterZFails");
    assert_eq!((failed[0].now, failed[0].seed), (22, 3));
    assert!(failed[0].error.contains("DuplicateName"));
    let fault = app.trace(*trace).unwrap();
    let dispatch = fault.dispatch.as_ref().unwrap();
    assert_eq!(dispatch.reaction_path, ["AfterZFails"]);
    assert_eq!(dispatch.code, "DuplicateName");
    let names: Vec<_> = app
        .topic_names(22)
        .unwrap()
        .into_iter()
        .map(|row| row.name.0)
        .collect();
    assert!(!names.contains(&"Transient".to_owned()));
    assert!(names.contains(&"After failure".to_owned()));
    assert!(app.is_draft(22, post).unwrap());
    assert!(app.run_after(23, 3).is_empty());
}

#[test]
fn generated_app_retains_only_the_latest_faults_with_stable_trace_ids() {
    let mut app = app();
    let committed_now = engine::Served::committed_now(&app);
    let ids = (0..260)
        .map(|now| {
            let Reply::Faulted(id) = app.register(
                now,
                3,
                RegisterInput {
                    name: accounting::values::Name("blocked".into()),
                },
            ) else {
                panic!("expected an unhandled reaction refusal");
            };
            id
        })
        .collect::<Vec<_>>();

    for (index, id) in ids.into_iter().enumerate() {
        assert_eq!(id.0, index as u64);
        let replay = app.trace(id).and_then(|fault| fault.replay());
        assert_eq!(
            replay.map(|replay| (replay.id, replay.now, replay.seed)),
            (index >= 4).then_some((id, (index as u64).max(committed_now), 3))
        );
    }
}

#[test]
fn an_outer_handler_cannot_catch_a_reactions_refusal_with_the_same_code() {
    let mut app = app();
    let Reply::Faulted(trace) = app.register(
        11,
        3,
        RegisterInput {
            name: accounting::values::Name("blocked".into()),
        },
    ) else {
        panic!("expected an unhandled reaction refusal");
    };
    let fault = app.trace(trace).unwrap();
    assert_eq!(fault.kind, FaultKind::UnhandledRefusal);
    let dispatch = fault.dispatch.as_ref().unwrap();
    assert_eq!(dispatch.action, "Topics.create");
    assert_eq!(dispatch.code, "DuplicateName");
    assert_eq!(dispatch.reaction_path, ["RejectBlockedRegistration"]);
    let answer = answered(app.resolve_account(
        12,
        3,
        ResolveAccountInput {
            username: accounting::values::Name("blocked".into()),
        },
    ));
    assert_eq!(answer.user, None);
}

#[test]
#[cfg(debug_assertions)]
fn sibling_selection_precedes_writes_and_conflicts_roll_back() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "original");
    let Reply::Faulted(trace) = app.edit_post(
        13,
        3,
        EditPostInput {
            post,
            body: posting::values::Body("sibling conflict".into()),
        },
    ) else {
        panic!("both siblings must select Featured before either renames it");
    };
    assert_eq!(app.trace(trace).unwrap().kind, FaultKind::SiblingWrite);
    let body = answered(app.read_post(
        14,
        3,
        ReadPostInput {
            post,
            requester: None,
        },
    ))
    .body;
    assert_eq!(body.0, "original");
    let _ = topic(&mut app, "Featured");
}

#[test]
fn views_and_registry_keep_row_names_and_reject_bad_inputs() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "Post");
    let category = topic(&mut app, "Featured");
    let token = answered(app.begin_session(13, 3, BeginSessionInput { subject: author })).token;
    let published = answered(app.publish(14, 3, PublishInput { token, post }));
    assert_eq!(published.published_at, Time(14));
    assert!(app.is_public(14, post).unwrap());
    app.run_after(15, 3);
    assert_eq!(app.category_posts(15, category).unwrap()[0].post, post);
    let feed = answered(app.dispatch("feed", 16, 3, &Value::Object(vec![])).unwrap());
    let row = &feed.as_list().unwrap()[0];
    assert!(
        row.required_field("topics").unwrap().as_list().unwrap()[0]
            .required_field("category")
            .is_ok()
    );
    let bad = Value::Object(vec![("size".into(), Value::Null)]);
    assert_eq!(
        app.dispatch("feed", 16, 3, &bad),
        Some(Reply::Failed("BadInput"))
    );
}

#[test]
fn replays_commons_account_resolution_through_the_registry() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../fixtures/compositions/examples/blog/acceptance/commons-resolve.json"
    ))
    .unwrap();
    let mut app = app();
    for step in fixture["steps"].as_array().unwrap() {
        let body = &step["body"];
        let address = step["target"].as_str().unwrap();
        let actual = if step["kind"] == "setup" {
            assert_eq!(address, "register-user");
            let user = register(&mut app, body["username"].as_str().unwrap());
            Value::Object(vec![("user".into(), user.encode(app.wire()))])
        } else {
            let input = Value::Object(vec![(
                "username".into(),
                Value::String(body["username"].as_str().unwrap().into()),
            )]);
            answered(app.dispatch(address, 12, 3, &input).unwrap())
        };
        let user = match actual.required_field("user").unwrap() {
            Value::String(id) => fixture["identities"].get(id).unwrap().clone(),
            Value::Null => serde_json::Value::Null,
            other => panic!("unexpected user: {other:?}"),
        };
        assert_eq!(json!({ "user": user }), step["response"], "{}", step["id"]);
    }
}

#[test]
fn exactly_one_queries_report_nonmembers() {
    let mut app = app();
    let ghost = Value::String("Posting.Posts~999".into());
    let post = PostingPostId::decode(&ghost, app.wire()).unwrap();
    assert_eq!(
        app.body_of(12, 3, BodyOfInput { post }),
        Reply::Failed("PostNotFound")
    );
    assert_eq!(
        app.read_body_using_code(12, 3, ReadBodyUsingCodeInput { post }),
        Reply::Failed("PostNotFound")
    );
    assert_eq!(
        app.body_when_present(12, 3, BodyWhenPresentInput { post: Some(post) }),
        Reply::Failed("PostNotFound")
    );
    let skipped = answered(app.body_when_present(12, 3, BodyWhenPresentInput { post: None }));
    assert_eq!(skipped.body, None);
    assert!(answered(app.body_from_lookup(12, 3, BodyFromLookupInput { post })).is_empty());
    assert_eq!(
        app.edit_post(
            12,
            3,
            EditPostInput {
                post,
                body: posting::values::Body("ignored".into())
            }
        ),
        Reply::Failed("PostNotFound")
    );
}

#[test]
fn an_instance_rename_preserves_the_first_wire_origin() {
    let mut app = app_with_aliases(&[OriginAlias {
        current: "Announcements.Posts",
        original: "Bulletins.Posts",
    }]);
    let author = register(&mut app, "ari");
    let post = answered(app.create_announcement(
        12,
        3,
        CreateAnnouncementInput {
            author,
            body: posting::values::Body("Earlier announcement".into()),
        },
    ))
    .post;
    assert_eq!(
        post.encode(app.wire()),
        Value::String("Bulletins.Posts~1".into())
    );
    for wire_name in ["Announcements.Posts~1", "Bulletins.Posts~1"] {
        let id = AnnouncementsPostId::decode(&Value::String(wire_name.into()), app.wire()).unwrap();
        assert_eq!(post, id);
    }
}

#[test]
fn handler_can_supply_missing_output_or_ignore_an_unused_output() {
    let mut app = app();
    let name = accounting::values::Name("ari".into());
    let first = answered(app.register_or_none(11, 3, RegisterOrNoneInput { name: name.clone() }));
    assert!(first.user.is_some());
    let duplicate =
        answered(app.register_or_none(12, 3, RegisterOrNoneInput { name: name.clone() }));
    assert_eq!(duplicate.user, None);
    let unchanged =
        answered(app.register_and_ignore(13, 3, RegisterAndIgnoreInput { name: name.clone() }));
    assert_eq!(unchanged.name, name);
}

#[test]
fn sessions_use_supplied_entropy_and_expire_at_the_flow_time() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let token = answered(app.begin_session(13, 3, BeginSessionInput { subject: author })).token;
    assert_eq!(token.0, "01".repeat(32));
    let first = answered(app.current(
        14,
        3,
        CurrentInput {
            token: token.clone(),
        },
    ));
    let later = answered(app.current(113, 3, CurrentInput { token }));
    assert_eq!(first.user, Some(author));
    assert_eq!(later.user, None);
}

#[test]
#[cfg(debug_assertions)]
fn sibling_checks_include_an_explicit_assignment_of_the_existing_value() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "original");
    let Reply::Faulted(trace) = app.edit_post(
        13,
        3,
        EditPostInput {
            post,
            body: posting::values::Body("same value first".into()),
        },
    ) else {
        panic!("an explicit assignment is a write even when it keeps the existing value");
    };
    assert_eq!(app.trace(trace).unwrap().kind, FaultKind::SiblingWrite);
}

#[test]
fn generated_names_leave_inputs_visible_in_comprehensions_and_membership() {
    let app = app();
    assert_eq!(
        answered(app.echo_items(11, 3, EchoItemsInput { items: vec![3, 4] })).copied,
        [3, 4]
    );
    assert!(
        answered(app.contains_number(
            11,
            3,
            ContainsNumberInput {
                a: vec![3, 4],
                number: 4
            }
        ))
        .found
    );
}

#[test]
fn set_inputs_reject_duplicates_and_compare_without_order() {
    let mut app = app();
    let input = Value::Object(vec![(
        "choices".into(),
        Value::List(vec![Value::Integer(1), Value::Integer(1)]),
    )]);
    assert_eq!(
        app.dispatch("countChoices", 12, 3, &input),
        Some(Reply::Failed("BadInput"))
    );
    let out = answered(app.same_choices(
        12,
        3,
        SameChoicesInput {
            left: vec![1, 2],
            right: vec![2, 1],
        },
    ));
    let counted = answered(app.count_choices(
        12,
        3,
        CountChoicesInput {
            choices: vec![1, 1, 2],
        },
    ));
    assert_eq!(counted.n, 2);
    assert!(out.same);
}

#[test]
fn an_optional_argument_skips_a_total_single_column_view() {
    let mut app = app();
    assert!(
        answered(app.skipped_total(11, 3, SkippedTotalInput { post: None }))
            .body
            .is_none()
    );
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "A body");
    assert_eq!(
        answered(app.skipped_total(11, 3, SkippedTotalInput { post: Some(post) }))
            .body
            .unwrap()
            .0,
        "A body"
    );
}

#[test]
fn predicate_sort_keys_still_surface_query_errors() {
    let app = app();
    let post =
        PostingPostId::decode(&Value::String("Posting.Posts~999".into()), app.wire()).unwrap();
    assert_eq!(
        app.ranked_probe(12, 3, RankedProbeInput { post }),
        Reply::Failed("PostNotFound")
    );
}

#[test]
fn non_member_outputs_fault_before_any_reaction_and_in_optional_and_many_queries() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let Reply::Faulted(trace) = app.create_post(
        12,
        3,
        CreatePostInput {
            author,
            body: posting::values::Body("ghost".into()),
        },
    ) else {
        panic!("expected boundary fault")
    };
    assert_eq!(app.trace(trace).unwrap().kind, FaultKind::InvalidOutput);
    assert_eq!(app.trace(trace).unwrap().declaration, "Posting.create.post");
    assert!(app.pending_after().unwrap().is_empty());
    let post = create(&mut app, author, "broken rows");
    let Reply::Faulted(trace) = app.broken_query(12, 3, BrokenQueryInput { post }) else {
        panic!("expected optional query fault")
    };
    assert_eq!(app.trace(trace).unwrap().kind, FaultKind::InvalidOutput);
    let Reply::Faulted(trace) = app.count_posts(12, 3, CountPostsInput {}) else {
        panic!("expected many-row query fault")
    };
    assert_eq!(app.trace(trace).unwrap().declaration, "Posting.posts.post");
}

#[test]
#[cfg(debug_assertions)]
fn sibling_assignments_include_an_existing_singleton_value() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "ok");
    let Reply::Faulted(trace) = app.edit_post(
        12,
        3,
        EditPostInput {
            post,
            body: posting::values::Body("limits".into()),
        },
    ) else {
        panic!("expected sibling conflict")
    };
    assert_eq!(app.trace(trace).unwrap().kind, FaultKind::SiblingWrite);
}

#[test]
fn direct_calls_keep_checks_and_transactions_and_skip_both_kinds_of_reactions() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = app
        .without_reactions(12, 3, |d| {
            let post = d
                .posting
                .create(author, posting::values::Body("direct".into()))?;
            assert!(d.posting.post_details(post).is_some());
            Ok(post)
        })
        .unwrap();
    assert!(app.pending_after().unwrap().is_empty());
    let decoded = post;
    assert!(!app.is_draft(12, decoded).unwrap());
    assert_eq!(
        app.without_reactions(13, 3, |d| {
            d.posting
                .edit(post, posting::values::Body("rolled back".into()))?;
            Err::<(), _>("Stop")
        }),
        Err(engine::Failure::Refused("Stop"))
    );
    assert_eq!(
        answered(app.body_of(14, 3, BodyOfInput { post: decoded })).0,
        "direct"
    );
    let ghost =
        PostingPostId::decode(&Value::String("Posting.Posts~999".into()), app.wire()).unwrap();
    assert_eq!(
        app.without_reactions(14, 3, |d| d
            .posting
            .edit(ghost, posting::values::Body("invalid".into()))),
        Err(engine::Failure::Refused("PostNotFound"))
    );
}

#[test]
fn invariant_computation_in_a_reaction_serves_every_case() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "original");
    assert!(matches!(
        app.edit_post(
            12,
            3,
            EditPostInput {
                post,
                body: posting::values::Body("cached label".into()),
            }
        ),
        Reply::Answered(_)
    ));
    assert_eq!(app.categories_for(12, post).unwrap().len(), 2);
}

#[test]
fn a_nested_total_row_can_read_the_same_outer_value_for_every_case() {
    let app = app();
    let rows = app
        .repeated_body(0, posting::values::Body("repeat me".into()))
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.details.body.0 == "repeat me"));
}

#[test]
fn reserved_app_methods_and_same_named_requests_both_compile() {
    let mut app = app();
    for (address, number) in [
        ("withoutReactions", 1),
        ("readView", 2),
        ("runRequest", 3),
        ("runAfter", 4),
    ] {
        let answer = answered(app.dispatch(address, 0, 0, &Value::Object(vec![])).unwrap());
        assert_eq!(
            answer.field("number").unwrap(),
            Some(&Value::Integer(number))
        );
    }
    assert!(app.run_after(0, 0).is_empty());
    assert_eq!(app.without_reactions(0, 0, |_| Ok(())), Ok(()));
}

#[test]
fn set_equality_and_distinct_are_recursive() {
    let app = app();
    let same = answered(app.compare_wrapped(
        0,
        0,
        CompareWrappedInput {
            left: vec![1, 2],
            right: vec![2, 1],
        },
    ));
    assert!(same.rows_match && same.lists_match);
    assert_eq!(same.remaining, 1);
    let different = answered(app.compare_wrapped(
        0,
        0,
        CompareWrappedInput {
            left: vec![1, 2],
            right: vec![1, 3],
        },
    ));
    assert!(!different.rows_match && !different.lists_match);
    assert_eq!(different.remaining, 2);
}

#[test]
fn direct_parameter_calls_allow_a_deleted_member_of_the_right_kind() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "a draft");
    app.without_reactions(12, 0, |d| {
        d.posting.delete(post)?;
        assert!(d.posting.post_details(post).is_none());
        d.publishing.reset_draft(post)
    })
    .unwrap();
    assert!(app.is_draft(13, post).unwrap());
}

#[test]
fn query_member_views_distinguish_absent_inputs_from_deleted_members() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let first = create(&mut app, author, "first");
    let second = create(&mut app, author, "second");

    app.without_reactions(12, 0, |d| {
        assert_eq!(d.posting.body_of(first)?.0, "first");
        assert_eq!(d.posting.body_or_empty(None).unwrap().0, "");
        assert_eq!(d.posting.body_or_empty(Some(second)).unwrap().0, "second");
        let bodies = d.posting.bodies(first, second).unwrap();
        assert_eq!(
            (bodies.first_body.0.as_str(), bodies.second_body.0.as_str()),
            ("first", "second")
        );

        d.posting.delete(second)?;
        assert!(d.posting.body_or_empty(Some(second)).is_none());
        assert!(d.posting.bodies(first, second).is_none());
        d.posting.delete(first)?;
        assert!(d.posting.bodies(first, second).is_none());
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_later_query_does_not_answer_after_a_direct_query_faults() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "valid");
    let result = app.without_reactions(12, 0, |d| {
        assert!(d.posting.broken_optional(post).is_none());
        assert_eq!(d.posting.body_of(post), Err("InternalError"));
        assert!(d.posting.post_details(post).is_none());
        Ok(())
    });
    assert!(
        matches!(result, Err(engine::Failure::Fault(fault)) if fault.kind == FaultKind::InvalidOutput)
    );
    assert!(
        matches!(app.broken_code_read(12, post), Err(NotFound::Fault(fault)) if fault.kind == FaultKind::InvalidOutput)
    );
}

#[test]
#[cfg(debug_assertions)]
fn assigning_the_existing_table_row_conflicts_with_a_later_sibling() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "original");
    let Reply::Faulted(id) = app.edit_post(
        12,
        0,
        EditPostInput {
            post,
            body: posting::values::Body("rewrite draft".into()),
        },
    ) else {
        panic!("expected conflicting assignments of the publication status");
    };
    assert_eq!(app.trace(id).unwrap().kind, FaultKind::SiblingWrite);
    assert!(app.is_draft(13, post).unwrap());
}

#[test]
fn answer_wire_names_view_rows_and_leaves_query_and_expression_values_flat() {
    let mut app = app();
    let category = topic(&mut app, "Featured");
    let empty = Value::Object(vec![]);
    let named = answered(app.dispatch("namedViewRows", 11, 0, &empty).unwrap());
    let flat = answered(app.dispatch("flatExpressionRows", 11, 0, &empty).unwrap());
    let rows = named.required_field("topics").unwrap().as_list().unwrap();
    let identities = flat.required_field("topics").unwrap().as_list().unwrap();
    assert_eq!(rows.len(), 2);
    for (row, id) in rows.iter().zip(identities) {
        assert_eq!(row.required_field("category").unwrap(), id);
    }
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "A labeled post");
    app.without_reactions(12, 0, |d| d.topics.add(category, post))
        .unwrap();
    let input = Value::Object(vec![("category".into(), category.encode(app.wire()))]);
    let values = answered(app.dispatch("unnamedQueryValues", 13, 0, &input).unwrap());
    assert_eq!(values, Value::List(vec![post.encode(app.wire())]));
}

#[test]
fn direct_calls_reject_a_parameter_from_another_app() {
    let mut other = app();
    let author = register(&mut other, "other");
    let post = create(&mut other, author, "other app");
    let mut blog = app();
    assert_eq!(
        blog.without_reactions(12, 0, |d| d.publishing.draft(post)),
        Err(engine::Failure::Refused("BadInput"))
    );
}

#[test]
fn a_request_named_end_is_distinct_from_runtime_request_completion() {
    let app = app();
    assert!(answered(app.end(0, 0, EndInput {})).ok);
}

#[test]
fn an_action_part_named_tx_reaches_the_implementation() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let post = create(&mut app, author, "original");
    let answer = answered(app.replace_body(
        12,
        3,
        ReplaceBodyInput {
            post,
            body: posting::values::Body("replacement".into()),
        },
    ));
    assert_eq!(answer.post, post);
    assert_eq!(
        answered(app.body_of(12, 3, BodyOfInput { post })).0,
        "replacement"
    );
}

#[test]
fn a_view_sorts_cases_before_applying_offset_and_limit() {
    let app = app();
    let page = app.topic_page(13, 1, 1).unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].name.0, "Other");
    assert!(app.topic_page(13, 1, 0).unwrap().is_empty());
}

#[test]
fn typed_set_inputs_normalize_and_all_encoded_sets_reject_duplicates() {
    let mut app = app();
    let answer = answered(app.list_as_choices(0, 0, ListAsChoicesInput {}));
    assert_eq!(answer.size, 1);
    let row = app.wrapped_choices(0, vec![1, 1]).unwrap();
    assert_eq!((row.size, row.choices.as_slice()), (1, &[1][..]));
    assert_eq!(
        WrappedChoicesRow::decode(&row.encode(app.wire()), app.wire()),
        Ok(row)
    );

    let choices = Value::List(vec![Value::Integer(1), Value::Integer(1)]);
    let malformed = engine::wire::object(vec![
        ("size", Value::Integer(2)),
        ("choices", choices.clone()),
    ]);
    assert_eq!(
        WrappedChoicesRow::decode(&malformed, app.wire()),
        Err(engine::wire::BadInput::DuplicateElement)
    );
    assert!(matches!(
        posting::CountChoicesOutput::decode(&malformed, app.wire()),
        Err(engine::wire::BadInput::DuplicateElement)
    ));
    let envelope = engine::wire::object(vec![
        ("reaction", Value::String("RecordChoicesLater".into())),
        ("version", Value::Integer(1)),
        ("payload", engine::wire::object(vec![("choices", choices)])),
    ]);
    assert_eq!(
        AfterRun::decode(&envelope, app.wire()),
        Err(engine::wire::BadInput::DuplicateElement)
    );
    let output = app
        .without_reactions(0, 0, |d| d.posting.count_choices(vec![2, 2]))
        .unwrap();
    assert_eq!((output.size, output.choices.as_slice()), (1, &[2][..]));
}

#[test]
fn a_public_view_row_name_does_not_collide_with_another_rows_shape() {
    let app = app();
    let row: AuthorBodyRow = app.author_body(0, 4).unwrap();
    assert_eq!(row.size, 4);
}

#[test]
fn an_after_envelope_reports_a_non_string_reaction() {
    let app = app();
    let malformed = engine::wire::object(vec![
        ("version", Value::Integer(1)),
        ("payload", Value::Object(vec![])),
        ("reaction", Value::Bool(true)),
    ]);
    assert_eq!(
        AfterRun::decode(&malformed, app.wire()),
        Err(engine::wire::BadInput::Expected("string"))
    );
}

#[test]
fn registry_distinguishes_committed_error_codes() {
    for (name, committed) in [
        ("label", &["CategoryMissing"][..]),
        ("renameAndReject", &["CategoryRenamed"]),
        ("discardAfterEnqueue", &[]),
    ] {
        let request = REQUESTS
            .iter()
            .find(|request| request.name == name)
            .unwrap();
        assert_eq!(request.committed_errors, committed, "{name}");
    }
}

#[test]
fn request_wire_shapes_match_the_snapshot() {
    use std::{fmt::Write, fs, path::Path};

    let mut snapshot = String::new();
    for address in [
        "readPost",
        "feed",
        "createPost",
        "/posts/publish",
        "recordChoices",
        "unnamedQueryValues",
    ] {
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
    let expected = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/compositions/examples/blog/request-shapes.txt");
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(expected, snapshot).unwrap();
    } else {
        assert_eq!(snapshot, fs::read_to_string(expected).unwrap());
    }
}

#[test]
fn the_engine_serves_an_app_through_the_registry() {
    use engine::{Code, Served, application::AfterOutcome};

    fn serve<A: Served>(
        app: &mut A,
        address: &str,
        input: &Value,
    ) -> (Reply<Value, Code>, Vec<AfterOutcome>) {
        let request = A::requests()
            .iter()
            .find(|request| request.address == address)
            .unwrap();
        let reply = request.run(app, 12, 3, input);
        let outcomes = app.run_after(13, 4);
        for outcome in &outcomes {
            if let AfterOutcome::Failed { trace, .. } = outcome {
                assert!(app.trace(*trace).is_some());
            }
        }
        (reply, outcomes)
    }

    let mut app = app();
    let input = engine::wire::object_from([("choices", Value::List(vec![Value::Integer(3)]))]);
    let (reply, outcomes) = serve(&mut app, "recordChoices", &input);
    assert_eq!(
        answered(reply).required_field("size"),
        Ok(&Value::Integer(1))
    );
    assert!(matches!(outcomes.as_slice(), [AfterOutcome::Done { .. }]));

    let (reply, outcomes) = serve(&mut app, "recordChoices", &input);
    assert_eq!(
        answered(reply).required_field("size"),
        Ok(&Value::Integer(1))
    );
    assert!(matches!(outcomes.as_slice(), [AfterOutcome::Failed { .. }]));
}

#[test]
fn a_sync_failure_stops_typed_wire_and_direct_calls() {
    use engine::{
        Served,
        persistence::{
            ChangeSet, Journal, JournalError, LoadError, LoadedState, MemoryJournal,
            SchemaDescription, Snapshot,
        },
    };

    struct FailAfterStartup(MemoryJournal);
    impl Journal for FailAfterStartup {
        fn store_id(&self) -> Result<[u8; 16], JournalError> {
            self.0.store_id()
        }

        fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
            self.0.load_state()
        }

        fn append(
            &mut self,
            sequence: u64,
            schema: &SchemaDescription,
            commit: &ChangeSet,
            checkpoint: Option<&Snapshot>,
        ) -> Result<(), JournalError> {
            self.0.append(sequence, schema, commit, checkpoint)
        }

        fn sync(&mut self) -> Result<u64, JournalError> {
            if self.0.replay().is_none() {
                self.0.sync()
            } else {
                Err(JournalError::Io {
                    file: "log-1".into(),
                    operation: "sync data",
                    detail: "sync failed".into(),
                })
            }
        }

        fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
            self.0.checkpoint(snapshot)
        }
    }

    let durable = MemoryJournal::new().unwrap();
    let mut app = start(
        Aliases::default(),
        Some(Box::new(FailAfterStartup(durable.clone()))),
    )
    .unwrap();
    let Reply::Faulted(trace) = app.register(
        11,
        3,
        RegisterInput {
            name: accounting::values::Name("ari".into()),
        },
    ) else {
        panic!("write must fault")
    };
    let stopped = Served::stopped(&app).unwrap().clone();
    assert_eq!(stopped.kind, FaultKind::Journal);
    assert_eq!(
        stopped.to_string(),
        "Application journal failed (persistence): Cannot sync data log-1: sync failed"
    );
    assert!(matches!(
        stopped.persistence_error(),
        Some(LoadError::Journal(JournalError::Io {
            operation: "sync data",
            ..
        }))
    ));
    assert_eq!(app.trace(trace).unwrap().kind, FaultKind::Journal);
    assert!(matches!(app.topic_names(12), Err(NotFound::Fault(fault)) if fault == stopped));
    assert!(
        matches!(app.without_reactions(12, 3, |_| -> Result<(), _> { panic!("ran after stop") }),
        Err(engine::Failure::Fault(fault)) if fault == stopped)
    );
    let register = App::requests()
        .iter()
        .find(|request| request.name == "register")
        .unwrap();
    assert!(matches!(
        register.run(&mut app, 12, 3, &Value::Null),
        Reply::Faulted(_)
    ));
    assert_eq!(Served::sync(&app), Err(stopped.clone()));
    assert_eq!(app.pending_after(), Err(stopped));
    assert!(app.snapshot().is_err());
    assert_eq!(durable.replay().unwrap().changes.len(), 1);
}

#[test]
fn queued_failed_and_finished_after_runs_survive_restart() {
    use engine::persistence::{Change, MemoryJournal};

    let journal = MemoryJournal::new().unwrap();
    let restart = || start(Aliases::default(), Some(Box::new(journal.clone()))).unwrap();
    let mut app = restart();
    let author = register(&mut app, "ari");
    create(&mut app, author, "fail after");
    let pending = app.snapshot().unwrap();
    let mut restored = restart();
    assert_eq!(restored.snapshot().unwrap(), pending);
    assert_eq!(restored.pending_after().unwrap().len(), 4);

    let outcomes = restored.run_after(22, 3);
    assert_eq!(outcomes.len(), 4);
    assert!(matches!(outcomes[0], AfterOutcome::Failed { .. }));
    assert!(restored.pending_after().unwrap().is_empty());
    let mut restarted = restart();
    assert_eq!(restarted.snapshot().unwrap(), restored.snapshot().unwrap());
    assert_eq!(restarted.failed_after().unwrap().len(), 1);
    assert!(restarted.run_after(23, 3).is_empty());

    let records = journal.replay().unwrap().changes;
    let enqueue = records
        .iter()
        .find(|record| record.request == "createPost")
        .unwrap();
    assert_eq!(
        enqueue
            .changes
            .iter()
            .filter(|change| matches!(change,
                Change::Row { block, value: Some(_), .. } if block == "$after.pending"
            ))
            .count(),
        4
    );
    let archived = records
        .iter()
        .find(|record| record.request == "AfterZFails")
        .unwrap();
    assert!(archived.changes.iter().any(|change| matches!(change,
        Change::Row { block, value: None, .. } if block == "$after.pending"
    )));
    assert!(archived.changes.iter().any(|change| matches!(change,
        Change::Row { block, value: Some(_), .. } if block == "$after.failed"
    )));
    let completed = records
        .iter()
        .find(|record| record.request == "AfterZZContinues")
        .unwrap();
    assert!(completed.changes.iter().any(|change| matches!(change,
        Change::Row { block, value: None, .. } if block == "$after.pending"
    )));
    assert!(completed.changes.iter().any(|change| matches!(change,
        Change::Row { block, value: Some(_), .. } if block == "Topics.Categories"
    )));
}

#[test]
fn an_unknown_pending_payload_refuses_startup() {
    use engine::persistence::{Change, ChangeSet, Journal, MemoryJournal};

    let mut journal = MemoryJournal::new().unwrap();
    let mut app = start(Aliases::default(), Some(Box::new(journal.clone()))).unwrap();
    let author = register(&mut app, "ari");
    create(&mut app, author, "first");
    let replay = journal.replay().unwrap();
    let pending = replay.changes.iter().flat_map(|commit| &commit.changes).find(|change| {
        matches!(change, Change::Row { block, value: Some(_), .. } if block == "$after.pending")
    }).unwrap();
    let mut unknown = pending.clone();
    if let Change::Row {
        value: Some(Value::Object(fields)),
        ..
    } = &mut unknown
    {
        fields[0].1 = Value::String("FormerReaction".into());
    }
    journal
        .append(
            replay.last_sequence + 1,
            &replay.schema,
            &ChangeSet {
                request: "old change".into(),
                trace: engine::TraceId(20),
                now: 20,
                changes: vec![unknown],
            },
            None,
        )
        .unwrap();
    journal.sync().unwrap();
    let Err(fault) = start(Aliases::default(), Some(Box::new(journal))) else {
        panic!("unknown payload loaded")
    };
    assert!(fault.to_string().contains(
        "Cannot load $after.pending: Missing stored schema for pending reaction FormerReaction"
    ));
}

#[test]
fn concept_local_normalization_bumps_are_checked() {
    use engine::persistence::{SchemaDescription, SchemaIssue};
    let mut current = SchemaDescription::default();
    crate::categorizing::State::describe(&mut current, "First");
    crate::listing::State::describe(&mut current, "Second");
    let names: Vec<_> = current
        .normalizations
        .iter()
        .filter(|(name, _)| name.ends_with(".Name"))
        .map(|(name, version)| (name.as_str(), *version))
        .collect();
    assert_eq!(names, [("First.Name", 1), ("Second.Name", 2)]);
    let mut stored = current.clone();
    stored
        .normalizations
        .iter_mut()
        .find(|(name, _)| name == "Second.Name")
        .unwrap()
        .1 = 1;
    assert_eq!(
        current.compatibility(&stored, &[]),
        Err(vec![SchemaIssue::ChangedValueNormalization(
            "Second.Name".into()
        )])
    );
}

#[test]
fn generated_pending_schema_identifies_value_types_and_normalization_versions() {
    let schema = App::schema_description();
    let payload = schema
        .after_payloads
        .iter()
        .find(|payload| payload.reaction == "AfterZZContinues")
        .unwrap();
    assert_eq!(payload.version, AfterRun::PAYLOAD_VERSION);
    assert_eq!(
        payload.fields,
        [(
            "body".into(),
            Value::List(vec![
                Value::String("value".into()),
                Value::String("Body".into()),
                Value::Integer(posting::values::Body::NORMALIZATION_VERSION.into()),
            ])
        )]
    );
}

#[test]
fn failed_after_history_survives_a_retired_reaction_and_reused_trace() {
    use engine::persistence::{Change, ChangeSet, Journal, MemoryJournal};

    let journal = MemoryJournal::new().unwrap();
    let mut app = start(Aliases::default(), Some(Box::new(journal.clone()))).unwrap();
    let author = register(&mut app, "ari");
    create(&mut app, author, "fail after");
    app.run_after(22, 3);
    assert!(app.pending_after().unwrap().is_empty());
    let mut expected = app.failed_after().unwrap().remove(0);
    let mut snapshot = app.snapshot().unwrap();
    drop(app);

    let Change::Row {
        value: Some(Value::Object(fields)),
        ..
    } = snapshot
        .state
        .iter_mut()
        .find(|change| matches!(change, Change::Row { block, .. } if block == "$after.failed"))
        .unwrap()
    else {
        panic!("missing failure row")
    };
    expected.reaction = "RetiredAfter".into();
    fields
        .iter_mut()
        .find(|(key, _)| key == "reaction")
        .unwrap()
        .1 = Value::String(expected.reaction.clone());
    let mut history = MemoryJournal::new().unwrap();
    history
        .append(
            1,
            &App::schema_description(),
            &ChangeSet {
                request: "startup".into(),
                now: 1,
                trace: engine::TraceId(0),
                changes: Vec::new(),
            },
            Some(&snapshot),
        )
        .unwrap();
    history.sync().unwrap();

    let mut app = start(Aliases::default(), Some(Box::new(history))).unwrap();
    assert!(app.pending_after().unwrap().is_empty());
    let Reply::Faulted(trace) = app.register(
        30,
        4,
        RegisterInput {
            name: accounting::values::Name("blocked".into()),
        },
    ) else {
        panic!("expected an unrelated fault")
    };
    assert_eq!(trace, engine::TraceId(0));
    assert_eq!(app.trace(trace).unwrap().replay().unwrap().now, 30);
    assert_eq!(app.failed_after().unwrap(), [expected]);
}

#[test]
fn a_view_page_leaves_later_cases_in_all_each_loops_unevaluated() {
    let mut app = app();
    let author = register(&mut app, "ari");
    let first = create(&mut app, author, "first");
    let second = create(&mut app, author, "second");
    let missing =
        PostingPostId::decode(&Value::String("Posting.Posts~999".into()), app.wire()).unwrap();
    let posts = vec![first, second, missing];

    let page = app.body_page(13, posts.clone(), 1, 1).unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].post, second);
    assert_eq!(page[0].details.body.0, "second");
    assert!(app.body_page(13, posts.clone(), 1, 2).is_err());
    assert!(app.has_body_page(13, posts, 1, 1).unwrap());
    assert!(!app.has_body_page(13, vec![first], usize::MAX, 1).unwrap());
}
