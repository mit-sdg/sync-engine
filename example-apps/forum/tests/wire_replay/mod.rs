//! Replays forum regression fixtures through direct calls, HTTP, and the journal.

use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

use crate::generated::{App, REQUESTS};
use engine::{
    EntropyUnavailable, Fault, Request, Served,
    persistence::{Change, Journal, OrderEdit, Snapshot},
    wire::Value,
};
use serde_json::Value as Json;

#[path = "background.rs"]
mod background;
#[path = "direct.rs"]
mod direct;
#[path = "../../../../crates/persistence/tests/support/file_oracle.rs"]
mod file_oracle;
#[path = "http.rs"]
mod http;
#[path = "migration.rs"]
mod migration;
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

    fn unordered(&self) -> &[&str] {
        match self.target() {
            "/links/backlinks" => &["sources"],
            "/tags/targets" | "/tags/targetsByName" => &["targets"],
            "Linking._getBacklinks" => &[""],
            _ => &[],
        }
    }
}

/// Replay keeps actual responses for references, even when a response differs.
fn replay(
    steps: &[Step<'_>],
    forum: &str,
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
            let diff = comparison.compare(step.response, &response, now, step.unordered());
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
    start_journal_app(now, seed, Arc::default(), None)
}

fn start_journal_app(
    now: u64,
    seed: u64,
    draw: Arc<AtomicU64>,
    journal: Option<Box<dyn Journal>>,
) -> Result<App, Fault> {
    let computing = crate::Computing::new("https://commons.example".into(), None);
    crate::start_with_journal(
        computing,
        now,
        seed,
        move |bytes| {
            for chunk in bytes.chunks_mut(8) {
                let next = draw
                    .try_update(Relaxed, Relaxed, |value| value.checked_add(1))
                    .map_err(|_| EntropyUnavailable)?
                    + 1;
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
        {"id": "reply", "kind": "send", "target": "/links/backlinks",
         "body": {"content": "see [[$post.post]]"},
         "response": {"sources": ["uuid#1", "uuid#2"], "stage": "Open"}},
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
    let differences = replay(&steps, "Hosting.Forums~1", |step, now, seed, input| {
        assert_eq!(seed, SEED);
        Ok(match step.id {
            "post" => wire(&json!({"post": "Posting.Posts~1", "createdAt": now})),
            "reply" => {
                assert_eq!(*input, wire(&json!({"content": "see [[Posting.Posts~1]]"})));
                wire(&json!({"sources": ["Posting.Posts~2", "Posting.Posts~1"], "stage": "Open"}))
            }
            "forbidden" => support::reply(engine::Reply::Failed("BadInput"))?,
            other => panic!("unresolved reference unexpectedly reached {other}"),
        })
    });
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

struct JournalDirectory(PathBuf);

impl JournalDirectory {
    fn new(purpose: &str) -> Self {
        let root = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let directory = root.join(format!(
            "forum-{purpose}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }

    fn open(&self) -> Box<dyn Journal> {
        persistence::open(&self.0, persistence::OpenMode::CreateIfMissing).unwrap()
    }

    fn copy_from(&self, source: &Self) {
        for entry in fs::read_dir(&self.0).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap();
        }
        for entry in fs::read_dir(&source.0).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() != "LOCK" {
                fs::copy(entry.path(), self.0.join(entry.file_name())).unwrap();
            }
        }
    }
}

impl Drop for JournalDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn creation_changes(snapshot: Snapshot) -> Vec<Change> {
    snapshot
        .state
        .into_iter()
        .filter_map(|change| match change {
            Change::Order { members, .. } if members.is_empty() => None,
            Change::Order { block, members } => Some(Change::OrderEdits {
                block,
                edits: members
                    .into_iter()
                    .map(|id| OrderEdit::Append { id })
                    .collect(),
            }),
            change => Some(change),
        })
        .collect()
}

fn canonical_response(step: &Step<'_>, mut response: Value) -> Value {
    let unordered = step.unordered();
    let sort = |value: &mut Value| {
        if let Value::List(items) = value {
            items.sort_by_cached_key(|item| engine::wire::json::encode_exact(item).unwrap());
        }
    };
    match &mut response {
        Value::Object(fields) => {
            for (name, value) in fields {
                if unordered.contains(&name.as_str()) {
                    sort(value);
                }
            }
        }
        value if unordered.contains(&"") => sort(value),
        _ => {}
    }
    response
}

fn check_persistence(steps: &[Step<'_>]) {
    let draw = Arc::default();
    let directory = JournalDirectory::new("journal");
    let copy = JournalDirectory::new("backup");
    let live = start_journal_app(START, SEED, Arc::clone(&draw), Some(directory.open())).unwrap();
    let initial = live.snapshot().unwrap();
    drop(live);
    let creation = directory.open().load_state().unwrap().unwrap();
    assert_eq!(creation.last_trace, engine::TraceId(0));
    assert_eq!(creation.source.unwrap().sequence, 1);
    let mut builder = engine::persistence::StateBuilder::new(App::schema_description());
    builder.apply_snapshot(initial.state).unwrap();
    assert_eq!(creation.state, builder.finish().unwrap());
    let live = start_journal_app(START, SEED, Arc::clone(&draw), Some(directory.open())).unwrap();
    let mut uninterrupted = start_replay_app(START, SEED).unwrap();
    let mut random = 17_u64;
    let mut restarts = 0;
    let mut live = Some(live);
    let mut restored = None;
    let mut check_backup = |app: &App, step: &Step<'_>, phase| {
        let sequence = app.sequences().durable;
        // Read-only steps and empty drains can share the same restored snapshot.
        if restored
            .as_ref()
            .is_none_or(|(saved, _)| *saved != sequence)
        {
            copy.copy_from(&directory);
            let loaded = persistence::read_state(&copy.0).unwrap();
            restored = Some((sequence, crate::rebuild_snapshot(loaded).unwrap()));
        }
        assert_eq!(
            restored.as_ref().unwrap().1,
            app.snapshot().unwrap(),
            "{}{phase}",
            step.id
        );
    };
    let differences = replay(steps, "Hosting.Forums~1", |step, now, seed, input| {
        let mut app = live.take().unwrap();
        let answer = execute(&mut app, step, now, seed, input);
        assert_eq!(
            answer.clone().map(|value| canonical_response(step, value)),
            execute(&mut uninterrupted, step, now, seed, input)
                .map(|value| canonical_response(step, value)),
            "{}",
            step.id
        );
        check_backup(&app, step, "");

        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        if random.is_multiple_of(7) {
            app.checkpoint().unwrap();
            let expected = app.snapshot().unwrap();
            drop(app);
            app = start_journal_app(now, seed, Arc::clone(&draw), Some(directory.open())).unwrap();
            assert_eq!(
                app.snapshot().unwrap(),
                expected,
                "{} after restart",
                step.id
            );
            restarts += 1;
        }
        assert_eq!(
            app.run_after(now, seed),
            uninterrupted.run_after(now, seed),
            "{}",
            step.id
        );
        check_backup(&app, step, " after drain");
        live = Some(app);
        answer
    });
    assert!(restarts > 0);
    assert!(differences.is_empty(), "\n{}", differences.join("\n"));
}

enum ReplayPaths {
    InProcessAndSnapshots,
    All,
}

fn check_replay(fixture: &str, count: usize, paths: ReplayPaths) {
    let fixture = serde_json::from_str(fixture).unwrap();
    let steps = steps(&fixture).unwrap();
    check_fixture(&steps, count);
    match paths {
        ReplayPaths::InProcessAndSnapshots => {
            let mut app = start_replay_app(START, SEED).unwrap();
            let differences = replay(&steps, "Hosting.Forums~1", |step, now, seed, input| {
                let answer = execute(&mut app, step, now, seed, input);
                app.run_after(now, seed);
                answer
            });
            assert!(differences.is_empty(), "\n{}", differences.join("\n"));
        }
        ReplayPaths::All => check_persistence(&steps),
    }
    background::check_fixture_snapshots(&steps);
    if matches!(paths, ReplayPaths::All) {
        let differences = http::replay(&steps).unwrap();
        assert!(differences.is_empty(), "\n{}", differences.join("\n"));
    }
}

macro_rules! replay_tests {
    ($default:ident, $all:ident, $fixture:literal, $count:literal) => {
        #[test]
        fn $default() {
            check_replay(
                include_str!($fixture),
                $count,
                ReplayPaths::InProcessAndSnapshots,
            );
        }

        #[test]
        #[ignore = "replays the fixture through all four paths"]
        fn $all() {
            check_replay(include_str!($fixture), $count, ReplayPaths::All);
        }
    };
}

replay_tests!(threads, threads_all_paths, "../fixtures/threads.json", 21);
replay_tests!(
    moderation,
    moderation_all_paths,
    "../fixtures/moderation.json",
    61
);
replay_tests!(
    notifications_mentions,
    notifications_mentions_all_paths,
    "../fixtures/notifications-mentions.json",
    60
);
replay_tests!(
    profiles_userpages,
    profiles_userpages_all_paths,
    "../fixtures/profiles-userpages.json",
    37
);
replay_tests!(
    reactions_bookmarks,
    reactions_bookmarks_all_paths,
    "../fixtures/reactions-bookmarks.json",
    48
);
replay_tests!(
    revisions_posts,
    revisions_posts_all_paths,
    "../fixtures/revisions-posts.json",
    44
);
replay_tests!(
    feed_satellites,
    feed_satellites_all_paths,
    "../fixtures/feed-satellites.json",
    76
);
replay_tests!(
    forum_links_pins_unread_account,
    forum_links_pins_unread_account_all_paths,
    "../fixtures/forum-links-pins-unread-account.json",
    64
);

#[test]
fn file_startup_checkpoints_an_added_optional_field() {
    use engine::{TraceId, persistence::ChangeSet};

    let directory = JournalDirectory::new("add-field");
    let initial = start_replay_app(START, SEED).unwrap().snapshot().unwrap();
    let mut former = App::schema_description();
    let posts = former
        .blocks
        .iter_mut()
        .find(|block| block.name == "Posting.Posts")
        .unwrap();
    assert!(
        posts
            .row
            .fields
            .iter()
            .any(|field| field.name == "editedAt" && field.optional)
    );
    posts.row.fields.retain(|field| field.name != "editedAt");
    let mut journal = directory.open();
    assert_eq!(journal.load_state().unwrap(), None);
    journal
        .append(
            1,
            &former,
            &ChangeSet {
                request: "startup".into(),
                now: START,
                trace: TraceId(0),
                changes: creation_changes(initial.clone()),
            },
            None,
        )
        .unwrap();
    journal.sync().unwrap();
    drop(journal);

    let copy = JournalDirectory::new("add-field-oracle");
    let (journal, oracle) = file_oracle::Oracle::open(
        &directory.0,
        &copy.0,
        persistence::OpenMode::Existing,
        u64::MAX,
        crate::rebuild_snapshot,
    );
    let app = start_journal_app(START, SEED, Arc::default(), Some(journal)).unwrap();
    let live = app.snapshot().unwrap();
    assert_eq!(live, initial);
    oracle.check_tail(&app, &live);
    drop(app);
    let replay = directory.open().load_state().unwrap().unwrap();
    let mut builder = engine::persistence::StateBuilder::new(App::schema_description());
    builder.apply_snapshot(initial.state).unwrap();
    assert_eq!(replay.state, builder.finish().unwrap());
    assert_eq!(replay.last_trace, TraceId(1));
    assert_eq!(replay.source.unwrap().file, directory.0.join("log-2"));
    assert!(!directory.0.join("snap-2").exists());
}

#[test]
fn file_startup_preserves_typed_schema_and_promise_failures() {
    use engine::{
        FaultKind, Promise, TraceId,
        persistence::{Block, BlockKind, ChangeSet, Collection, LoadError, SchemaIssue},
    };

    for incompatible in [true, false] {
        let directory = JournalDirectory::new(if incompatible {
            "schema-error"
        } else {
            "promise-error"
        });
        let mut schema = App::schema_description();
        let mut snapshot = start_replay_app(START, SEED).unwrap().snapshot().unwrap();
        if incompatible {
            let name = "Removed.Declaration";
            schema.blocks.push(Block {
                name: name.into(),
                kind: BlockKind::Owned(Collection::Set),
                row: Default::default(),
            });
            snapshot.state.push(Change::Counter {
                block: name.into(),
                last: 0,
            });
        } else {
            snapshot.state.retain(
                |change| !matches!(change, Change::Row { block, .. } if block == "Hosting.Forums"),
            );
        }
        let mut journal = directory.open();
        assert_eq!(journal.load_state().unwrap(), None);
        journal
            .append(
                1,
                &schema,
                &ChangeSet {
                    request: "startup".into(),
                    now: START,
                    trace: TraceId(0),
                    changes: creation_changes(snapshot),
                },
                None,
            )
            .unwrap();
        journal.sync().unwrap();
        drop(journal);

        let Err(fault) = start_journal_app(START, SEED, Arc::default(), Some(directory.open()))
        else {
            panic!("invalid stored state unexpectedly loaded");
        };
        let Some(LoadError::At { location, error }) = fault.persistence_error() else {
            panic!("missing typed persistence failure: {fault}");
        };
        assert_eq!(location.file, directory.0.join("log-1"));
        assert_eq!(location.sequence, 1);
        if incompatible {
            assert_eq!(location.offset, 0);
            assert!(
                matches!(error.as_ref(), LoadError::Schema(issues) if issues == &[SchemaIssue::RemovedBlock("Removed.Declaration".into())])
            );
        } else {
            assert!(location.offset > 0);
            assert!(
                matches!(error.as_ref(), LoadError::Promises(faults) if faults.iter().any(|fault| fault.kind == FaultKind::Promise(Promise::SetMember)))
            );
        }
    }
}
