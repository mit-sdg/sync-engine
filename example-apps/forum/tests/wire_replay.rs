//! Commons fixtures checked against the registry and replay input format.
//! The JSON copies are from Commons 78d716747dfba439d5ad15270bed5709306c0f4d.

use std::collections::BTreeMap;

use engine::{EntropyUnavailable, Fault, Reply, wire::Value};
use forum::generated::{App, Concepts, Initial, REQUESTS, Request};
use serde_json::Value as Json;

#[path = "wire_replay/support.rs"]
mod support;
use support::{Comparison, adapt_input, resolve, wire};

const START: u64 = 1_800_000_000_000;
const SEED: u64 = 3;

enum Operation<'a> {
    Request(&'static Request),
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
pub fn start_replay_app(concepts: Concepts) -> Result<App, Fault> {
    let mut draw = 0_u64;
    App::start(Initial {}, concepts, START, SEED, move |bytes| {
        for chunk in bytes.chunks_mut(8) {
            draw = draw.checked_add(1).ok_or(EntropyUnavailable)?;
            chunk.copy_from_slice(&draw.to_le_bytes()[..chunk.len()]);
        }
        Ok(())
    })
}

/// Replays a fixture once startup and direct access to the app's concepts are available.
pub fn replay_app(
    app: &mut App,
    fixture: &str,
    unordered: &[(&str, &str)],
    mut direct: impl FnMut(&mut App, &str, u64, u64, &Value) -> Result<Value, String>,
) -> Result<Vec<String>, String> {
    let fixture: Json = serde_json::from_str(fixture).map_err(|error| error.to_string())?;
    let steps = steps(&fixture)?;
    let lookup = app
        .dispatch("/forum", START, SEED, &Value::Object(Vec::new()))
        .ok_or_else(|| "missing /forum request".to_string())?;
    let lookup = support::reply(lookup)?;
    let Value::String(forum) = lookup
        .required_field("forum")
        .map_err(|error| error.to_string())?
    else {
        return Err("the /forum request did not return an identity".into());
    };
    Ok(replay(
        &steps,
        forum,
        unordered,
        |step, now, seed, input| match step.operation {
            Operation::Request(request) => match request.run(app, now, seed, input) {
                Reply::Faulted(id) => Err(format!("app fault {id:?}: {:?}", app.trace(id))),
                reply => support::reply(reply),
            },
            _ => direct(app, step.target(), now, seed, input),
        },
    ))
}

fn steps(fixture: &Json) -> Result<Vec<Step<'_>>, String> {
    fixture["steps"]
        .as_array()
        .ok_or_else(|| "fixture must have a steps array".to_string())?
        .iter()
        .map(Step::read)
        .collect()
}

fn check_fixture(text: &str, count: usize) {
    let fixture: Json = serde_json::from_str(text).unwrap();
    let steps = steps(&fixture).unwrap();
    assert_eq!(steps.len(), count);
    // App startup and direct concept calls are blocked. Check the fixtures' reference graph
    // and registry addresses against the recorded responses without invoking any request.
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

macro_rules! check_fixtures {
    ($($name:ident, $file:literal, $count:literal;)*) => {
        $(
            #[test]
            fn $name() {
                check_fixture(include_str!(concat!("fixtures/", $file, ".json")), $count);
            }
        )*
    };
}

check_fixtures! {
    threads_fixture_inputs, "threads", 21;
    moderation_fixture_inputs, "moderation", 61;
    notifications_mentions_fixture_inputs, "notifications-mentions", 60;
    profiles_userpages_fixture_inputs, "profiles-userpages", 37;
    reactions_bookmarks_fixture_inputs, "reactions-bookmarks", 48;
    revisions_posts_fixture_inputs, "revisions-posts", 44;
    feed_satellites_fixture_inputs, "feed-satellites", 76;
    forum_links_pins_unread_account_fixture_inputs, "forum-links-pins-unread-account", 64;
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
        "Hosting.Forums/1",
        &[("reply", "users")],
        |step, now, seed, input| {
            assert_eq!(seed, SEED);
            Ok(match step.id {
                "post" => wire(&json!({"post": "Posting.Posts/1", "createdAt": now})),
                "reply" => {
                    assert_eq!(*input, wire(&json!({"content": "see [[Posting.Posts/1]]"})));
                    wire(
                        &json!({"users": ["Posting.Posts/2", "Posting.Posts/1"], "status": "Open"}),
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
    let adapted = adapt_input(input, "Hosting.Forums/12").unwrap();
    assert_eq!(
        adapted,
        wire(&json!({
            "context": "Hosting.Forums/12",
            "role": "administrator",
            "post": format!("Posting.Posts/{}", u64::MAX - 4),
            "parent": format!("Conversing.Nodes/{}", u64::MAX - 2)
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
                ("post".into(), Value::String("Posting.Posts/1".into())),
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
                &wire(&json!({"post":"Posting.Posts/2"})),
                START,
                &[],
                "read",
            )
            .is_err()
    );
}

#[test]
fn threads_ghost_parent_decodes_as_a_node_without_allocating_it() {
    use engine::{
        Origin, Ref, Store,
        wire::{Wire, WireCx},
    };
    use forum::generated::{ConversingNodeId, ReplyToThreadInput};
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
        "Hosting.Forums/1",
    )
    .unwrap();

    let decoded = ReplyToThreadInput::decode(&input, &context).unwrap();
    let parent: Ref = decoded.parent.into();
    assert_eq!(
        context.encode_identity(parent),
        Value::String(format!("Conversing.Nodes/{}", u64::MAX - 2))
    );
}
