//! Replays Commons fixtures through a live forum server.
//! The JSON copies are from Commons 78d716747dfba439d5ad15270bed5709306c0f4d.

use std::{cell::Cell, collections::BTreeMap, rc::Rc};

use crate::generated::{App, REQUESTS};
use engine::{
    EntropyUnavailable, Fault, Request,
    persistence::{Journal, MemoryJournal},
    wire::Value,
};
use serde_json::Value as Json;

#[path = "direct.rs"]
mod direct;
#[path = "http.rs"]
mod http;
#[path = "support.rs"]
mod support;
use support::{Comparison, adapt_input, resolve, wire};

const START: u64 = 1_800_000_000_000;
const SEED: u64 = 3;

enum Operation<'a> {
    Request(&'static Request<App>),
    RegisterUser,
    Concept(&'a str),
}

struct Step<'a> {
    id: &'a str,
    operation: Operation<'a>,
    body: &'a Json,
    response: &'a Json,
}

impl<'a> Step<'a> {
    fn read(step: &'a Json) -> Result<Self, String> {
        let field = |name: &str| {
            step.get(name)
                .ok_or_else(|| format!("missing step field {name}"))
        };
        let text = |name: &str| {
            field(name)?
                .as_str()
                .ok_or_else(|| format!("step field {name} must be text"))
        };
        let id = text("id")?;
        let target = text("target")?;
        let operation = match text("kind")? {
            "send" => Operation::Request(
                REQUESTS
                    .iter()
                    .find(|request| request.address == target)
                    .ok_or_else(|| format!("{id}: unknown request {target}"))?,
            ),
            "setup" if target == "register-user" => Operation::RegisterUser,
            "concept" if target.split_once('.').is_some() => Operation::Concept(target),
            kind => return Err(format!("{id}: unsupported operation {kind} {target}")),
        };
        Ok(Self {
            id,
            operation,
            body: field("body")?,
            response: field("response")?,
        })
    }

    fn target(&self) -> &str {
        match self.operation {
            Operation::Request(request) => request.address,
            Operation::RegisterUser => "register-user",
            Operation::Concept(name) => name,
        }
    }
}

/// Replay keeps actual responses for references, even when a response differs.
fn replay(
    steps: &[Step<'_>],
    forum: &str,
    unordered: &[(&str, &str)],
    mut execute: impl FnMut(&Step<'_>, u64, u64, &Value) -> Result<Value, String>,
) -> Vec<String> {
    let mut responses = BTreeMap::new();
    let mut comparison = Comparison::default();
    let mut differences = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        let now = START + index as u64;
        let result = resolve(&wire(step.body), &responses)
            .and_then(|body| adapt_input(body, forum))
            .and_then(|input| execute(step, now, SEED, &input));
        let result = result.and_then(|response| {
            let diff = comparison.compare(step.response, &response, now, unordered, step.id);
            responses.insert(step.id, response);
            diff
        });
        if let Err(difference) = result {
            comparison.interrupt();
            differences.push(format!("{} ({}): {difference}", step.id, step.target()));
        }
    }
    differences
}

/// Starts a replay with deterministic entropy, clock, and random seed.
fn start_replay_app(now: u64, seed: u64) -> Result<App, Fault> {
    start_journal_app(now, seed, Rc::default(), None)
}

fn start_journal_app(
    now: u64,
    seed: u64,
    draw: Rc<Cell<u64>>,
    journal: Option<Box<dyn Journal>>,
) -> Result<App, Fault> {
    let computing = crate::Computing::new("https://commons.example".into(), None);
    crate::start_with_journal(
        computing,
        now,
        seed,
        move |bytes| {
            for chunk in bytes.chunks_mut(8) {
                let next = draw.get().checked_add(1).ok_or(EntropyUnavailable)?;
                draw.set(next);
                chunk.copy_from_slice(&next.to_le_bytes()[..chunk.len()]);
            }
            Ok(())
        },
        journal,
    )
}

fn steps(fixture: &Json) -> Result<Vec<Step<'_>>, String> {
    fixture["steps"]
        .as_array()
        .ok_or_else(|| "fixture must have a steps array".to_string())?
        .iter()
        .map(Step::read)
        .collect()
}

fn check_fixture(steps: &[Step<'_>], count: usize) {
    assert_eq!(steps.len(), count);
    // Check the fixture references and registry addresses before running real requests.
    let mut responses = BTreeMap::new();
    for step in steps {
        resolve(&wire(step.body), &responses)
            .unwrap_or_else(|error| panic!("{}: {error}", step.id));
        assert!(
            responses.insert(step.id, wire(step.response)).is_none(),
            "duplicate step {}",
            step.id
        );
    }
}

#[test]
fn replay_uses_actual_responses_and_keeps_running_after_a_mismatch() {
    use serde_json::json;

    let fixture = json!([
        {"id": "post", "kind": "send", "target": "/threads/create", "body": {},
         "response": {"post": "uuid#1", "createdAt": "<date>"}},
        {"id": "reply", "kind": "send", "target": "/threads/reply",
         "body": {"content": "see [[$post.post]]"},
         "response": {"users": ["uuid#1", "uuid#2"], "status": "open"}},
        {"id": "unknown", "kind": "send", "target": "/threads/get",
         "body": {"conversation": "$reply.missing"},
         "response": {"thread": []}},
        {"id": "forbidden", "kind": "send", "target": "/threads/reply", "body": {},
         "response": {"error": "INVALID_INPUT"}}
    ]);
    let steps: Vec<_> = fixture
        .as_array()
        .unwrap()
        .iter()
        .map(|step| Step::read(step).unwrap())
        .collect();
    let differences = replay(
        &steps,
        "Hosting.Forums~1",
        &[("reply", "users")],
        |step, now, seed, input| {
            assert_eq!(seed, SEED);
            Ok(match step.id {
                "post" => wire(&json!({"post": "Posting.Posts~1", "createdAt": now})),
                "reply" => {
                    assert_eq!(*input, wire(&json!({"content": "see [[Posting.Posts~1]]"})));
                    wire(
                        &json!({"users": ["Posting.Posts~2", "Posting.Posts~1"], "status": "Open"}),
                    )
                }
                "forbidden" => support::reply(engine::Reply::Failed("BadInput"))?,
                other => panic!("unresolved reference unexpectedly reached {other}"),
            })
        },
    );
    assert_eq!(
        differences,
        ["unknown (/threads/get): unresolved reference $reply.missing"]
    );
}

#[test]
fn fixture_input_aliases_preserve_kinds_and_leave_role_names_to_the_request() {
    use serde_json::json;

    let input = wire(&json!({
        "context": "forum",
        "role": "administrator",
        "post": "x-bare",
        "parent": "00000000-0000-7000-8000-00000000dead"
    }));
    let adapted = adapt_input(input, "Hosting.Forums~12").unwrap();
    assert_eq!(
        adapted,
        wire(&json!({
            "context": "Hosting.Forums~12",
            "role": "administrator",
            "post": format!("Posting.Posts~{}", u64::MAX - 4),
            "parent": format!("Conversing.Nodes~{}", u64::MAX - 2)
        }))
    );
}

#[test]
fn replay_keeps_identities_after_a_different_field_mismatches() {
    use serde_json::json;

    let mut comparison = Comparison::default();
    let mismatch = comparison
        .compare(
            &json!({"post":"uuid#1", "priority":3, "title":"expected"}),
            &Value::Object(vec![
                ("post".into(), Value::String("Posting.Posts~1".into())),
                ("priority".into(), Value::Decimal("3".into())),
                ("title".into(), Value::String("actual".into())),
            ]),
            START,
            &[],
            "created",
        )
        .unwrap_err();
    assert!(mismatch.starts_with("title:"));
    assert!(
        comparison
            .compare(
                &json!({"post":"uuid#1"}),
                &wire(&json!({"post":"Posting.Posts~2"})),
                START,
                &[],
                "read",
            )
            .is_err()
    );
}

#[test]
fn threads_ghost_parent_decodes_as_a_node_without_allocating_it() {
    use crate::generated::{ConversingNodeId, ReplyToThreadInput};
    use engine::{
        Origin, Ref, Store,
        wire::{Wire, WireCx},
    };
    use serde_json::json;

    let mut store = Store::new().unwrap();
    let origin = Origin::new(&mut store).unwrap();
    let mut context = WireCx::default();
    context.register_origin("Conversing.Nodes", origin).unwrap();
    context.set_kind::<ConversingNodeId>(&[origin]);
    let input = adapt_input(
        wire(&json!({
            "session": "setup-session",
            "parent": "00000000-0000-7000-8000-00000000dead",
            "content": "Into the void"
        })),
        "Hosting.Forums~1",
    )
    .unwrap();

    let decoded = ReplyToThreadInput::decode(&input, &context).unwrap();
    let parent: Ref = decoded.parent.into();
    assert_eq!(
        context.encode_identity(parent),
        Value::String(format!("Conversing.Nodes~{}", u64::MAX - 2))
    );
}

fn execute(
    app: &mut App,
    step: &Step<'_>,
    now: u64,
    seed: u64,
    input: &Value,
) -> Result<Value, String> {
    match step.operation {
        Operation::Request(request) => support::reply(request.run(app, now, seed, input)),
        _ => direct::execute(app, step.target(), now, seed, input),
    }
}

fn check_persistence(steps: &[Step<'_>], known: &[&str]) {
    let draw = Rc::default();
    let mut journal = MemoryJournal::default();
    let mut live = start_journal_app(
        START,
        SEED,
        Rc::clone(&draw),
        Some(Box::new(journal.clone())),
    )
    .unwrap();
    let mut uninterrupted = start_replay_app(START, SEED).unwrap();
    let creation = journal.load().unwrap().unwrap();
    assert_eq!(creation.changes.len(), 1);
    assert_eq!(creation.changes[0].request, "startup");
    assert_eq!(creation.changes[0].changes, live.snapshot().unwrap().state);
    let mut random = 17_u64;
    let mut restarts = 0;
    let differences = replay(steps, "Hosting.Forums~1", &[], |step, now, seed, input| {
        let answer = execute(&mut live, step, now, seed, input);
        assert_eq!(
            answer,
            execute(&mut uninterrupted, step, now, seed, input),
            "{}",
            step.id
        );

        let mut rebuilt =
            start_journal_app(now, seed, Rc::clone(&draw), Some(Box::new(journal.clone())))
                .unwrap();
        assert_eq!(
            rebuilt.snapshot().unwrap(),
            live.snapshot().unwrap(),
            "{}",
            step.id
        );

        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        if random.is_multiple_of(7) {
            std::mem::swap(&mut rebuilt, &mut live);
            restarts += 1;
        }
        assert_eq!(
            live.run_after(now, seed),
            uninterrupted.run_after(now, seed),
            "{}",
            step.id
        );
        let drained =
            start_journal_app(now, seed, Rc::clone(&draw), Some(Box::new(journal.clone())))
                .unwrap();
        assert_eq!(
            drained.snapshot().unwrap(),
            live.snapshot().unwrap(),
            "{} after drain",
            step.id
        );
        answer
    });
    assert!(restarts > 0);
    assert_eq!(differences, known, "\n{}", differences.join("\n"));
}

fn check_replay(fixture: &str, count: usize, known: &[&str]) {
    let fixture = serde_json::from_str(fixture).unwrap();
    let steps = steps(&fixture).unwrap();
    check_fixture(&steps, count);
    check_persistence(&steps, known);
    let differences = http::replay(&steps).unwrap();
    assert_eq!(differences, known, "\n{}", differences.join("\n"));
}

#[test]
fn threads() {
    check_replay(include_str!("../fixtures/threads.json"), 21, &[]);
}

#[test]
fn moderation() {
    check_replay(include_str!("../fixtures/moderation.json"), 61, &[]);
}

#[test]
fn notifications_mentions() {
    check_replay(
        include_str!("../fixtures/notifications-mentions.json"),
        60,
        &[],
    );
}

#[test]
fn profiles_userpages() {
    check_replay(include_str!("../fixtures/profiles-userpages.json"), 37, &[]);
}

#[test]
fn reactions_bookmarks() {
    check_replay(
        include_str!("../fixtures/reactions-bookmarks.json"),
        48,
        // Commons passes `user` to a query that reads `reactor`, so its fixture records no rows.
        &[
            r#"reactionsByUserMara (Reacting._getReactionsByUser): : expected [], got List([Object([("reaction", String("Reacting.Reactions~2")), ("target", String("Posting.Posts~1")), ("kind", String("up"))]), Object([("reaction", String("Reacting.Reactions~3")), ("target", String("Posting.Posts~1")), ("kind", String("heart"))])])"#,
        ],
    );
}

#[test]
fn revisions_posts() {
    check_replay(include_str!("../fixtures/revisions-posts.json"), 44, &[]);
}

#[test]
fn feed_satellites() {
    check_replay(include_str!("../fixtures/feed-satellites.json"), 76, &[]);
}

#[test]
fn forum_links_pins_unread_account() {
    check_replay(
        include_str!("../fixtures/forum-links-pins-unread-account.json"),
        64,
        &[],
    );
}
