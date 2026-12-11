use std::sync::atomic::Ordering::Relaxed;

use engine::{
    Reply, Served,
    persistence::{Journal, Snapshot},
    wire::{Value as Wire, json as wire_json},
};
use tasks::generated::App;

use super::{drivers::Harness, file_oracle::Oracle, *};

#[path = "replay/script.rs"]
mod script;
use script::{NOW, Step, script};

fn encode_input(value: &Value) -> Wire {
    wire_json::decode(value.to_string().as_bytes(), 65_536).unwrap()
}

fn response(reply: Reply<Wire, &'static str>) -> Value {
    match reply {
        Reply::Answered(answer) => {
            serde_json::from_slice(&wire_json::encode(&answer).unwrap()).unwrap()
        }
        Reply::Failed(error) => json!({"error":error}),
        other => panic!("unexpected reply {other:?}"),
    }
}

fn dispatch(app: &mut App, step: &Step) -> Value {
    response(
        app.dispatch(step.address, step.at, 0, &encode_input(&step.input))
            .unwrap(),
    )
}

fn replay(steps: &[Step], mut run: impl FnMut(usize, &Step) -> Value) {
    for (index, step) in steps.iter().enumerate() {
        assert_eq!(
            run(index, step),
            step.answer,
            "step {index} ({})",
            step.address
        );
    }
}

#[test]
fn scripted_workload_matches_in_memory_restart_background_snapshots_and_http() {
    let steps = script();
    let journal = engine::persistence::MemoryJournal::new().unwrap();
    let mut app = drivers::start(Some(Box::new(journal)), NOW).unwrap();
    replay(&steps, |_, step| dispatch(&mut app, step));
    let expected = app.snapshot().unwrap();

    for background in [false, true] {
        let scratch = Scratch::new(if background {
            "replay-snapshots"
        } else {
            "replay-restart"
        });
        let compare = scratch.0.join("oracle");
        fs::create_dir(&compare).unwrap();
        let open = |mode| {
            if background {
                let (journal, oracle) =
                    Oracle::open(&scratch.data(), &compare, mode, 1, tasks::rebuild_snapshot);
                (journal, Some(oracle))
            } else {
                (
                    persistence::open(scratch.data(), mode).unwrap() as Box<dyn Journal>,
                    None,
                )
            }
        };
        let (journal, mut oracle) = open(OpenMode::CreateIfMissing);
        let mut app = Some(drivers::start(Some(journal), NOW).unwrap());
        replay(&steps, |index, step| {
            if index == 17 {
                app.take().unwrap().finish_journal().unwrap();
                let (journal, witness) = open(OpenMode::Existing);
                oracle = witness;
                app = Some(drivers::start(Some(journal), step.at).unwrap());
            }
            let app = app.as_mut().unwrap();
            let answer = dispatch(app, step);
            if let Some(oracle) = &mut oracle {
                oracle.maintain(app, || app.snapshot().unwrap(), step.at);
            }
            answer
        });
        let app = app.unwrap();
        app.finish_journal().unwrap();
        if let Some(oracle) = oracle {
            assert!(oracle.rollovers >= 2);
            oracle.check_tail(&app, &expected);
        }
        assert_eq!(app.snapshot().unwrap(), expected);
        drop(app);
        check_reopened(&scratch, &expected);
    }

    let scratch = Scratch::new("replay-http");
    let harness = Harness::open(
        Some(persistence::open(scratch.data(), OpenMode::CreateIfMissing).unwrap()),
        NOW,
    );
    let client = Client::new(harness.addr);
    replay(&steps, |_, step| {
        harness.clock.store(step.at, Relaxed);
        if !step.address.starts_with('/') {
            return response(
                harness
                    .context
                    .request(step.address, encode_input(&step.input))
                    .unwrap(),
            );
        }
        let mut input = step.input.as_object().unwrap().clone();
        let cookie = input
            .remove("session")
            .map(|session| format!("__Host-tasks={}", session.as_str().unwrap()));
        let mut reply = client
            .send(
                &format!("/api{}", step.address),
                cookie.as_deref(),
                Some(&Value::Object(input)),
            )
            .unwrap();
        assert_eq!(reply.status, step.status);
        if step.address == "/auth/login" {
            assert!(reply.json.get("session").is_none());
            assert!(reply.json.get("expiresAt").is_none());
            let header = reply.headers[header::SET_COOKIE].to_str().unwrap();
            assert!(header.contains("Max-Age=86400"));
            reply.json["expiresAt"] = json!(step.at + 86_400_000);
            reply.json["session"] = json!(reply.cookie().split_once('=').unwrap().1);
        } else if step.address == "/auth/logout" {
            assert!(
                reply.headers[header::SET_COOKIE]
                    .to_str()
                    .unwrap()
                    .contains("Max-Age=0")
            );
        }
        reply.json
    });
    let observed = harness
        .writer
        .run_shared(|app, _, _| app.snapshot().unwrap())
        .unwrap();
    assert_eq!(observed, expected);
    harness.finish().unwrap();
    check_reopened(&scratch, &expected);
}

fn check_reopened(scratch: &Scratch, expected: &Snapshot) {
    let loaded = persistence::read_state(scratch.data()).unwrap();
    assert_eq!(&tasks::rebuild_snapshot(loaded).unwrap(), expected);
}
