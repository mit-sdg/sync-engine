use engine::{
    Reply, Served,
    wire::{Value as StoredValue, Wire, WireCx},
};
use forum::{
    Computing,
    generated::{App, LogoutInput, MeInput},
    sessioning::values::{Token, TokenHash},
};

use super::*;

const SESSIONS: &str = "Sessioning.Sessions";
const SESSION: &str = "Sessioning.Sessions~1";
const OLD_LOG: &[u8] = include_bytes!("../fixtures/pre-hashed-tokens-store/log-1");

fn reopen(scratch: &Scratch, now: u64) -> App {
    let journal = persistence::open(scratch.data(), OpenMode::Existing).unwrap();
    forum::start_with_journal(
        Computing::new("http://localhost:8080".into(), None),
        now,
        0,
        |_| Err(engine::EntropyUnavailable),
        Some(journal),
    )
    .unwrap()
}

fn contains(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn login_token_survives_a_checkpoint_and_logout_without_entering_storage_or_logs() {
    let scratch = Scratch::new("session-token");
    let mut server = Server::spawn(
        &scratch,
        u64::MAX,
        Some(&setup_verifier()),
        OpenMode::CreateIfMissing,
    );
    let client = server.ready(&scratch);
    let user = register(&client);
    let cookie = client.post("/api/auth/login", None, credentials()).cookie();
    let token = cookie.split_once('=').unwrap().1;
    server.kill();

    let log = fs::read(scratch.data().join("log-1")).unwrap();
    assert!(contains(&log, "\"tokenHash\":["));
    assert!(!contains(&log, token));
    let loaded = persistence::read_state(scratch.data()).unwrap();
    let app = reopen(&scratch, loaded.committed_now);
    app.checkpoint().unwrap();
    drop(app);
    let snapshot = fs::read(
        scratch
            .data()
            .join(format!("snap-{}", loaded.last_sequence)),
    )
    .unwrap();
    assert!(contains(&snapshot, "\"tokenHash\":["));
    assert!(!contains(&snapshot, token));

    let mut server = Server::spawn(&scratch, u64::MAX, None, OpenMode::Existing);
    let client = server.ready(&scratch);
    let me = client.post("/api/auth/me", Some(&cookie), json!({}));
    assert_eq!(me.json["user"], user);
    let logout = client.post("/api/auth/logout", Some(&cookie), json!({}));
    assert_eq!(logout.json["ok"], true);
    let me = client
        .send("/api/auth/me", Some(&cookie), Some(&json!({})))
        .unwrap();
    assert_eq!(me.status, 401);
    assert!(!scratch.log().contains(token));
}

#[test]
fn migration_keeps_the_old_token_working_until_logout() {
    let scratch = Scratch::new("migrate-session-token");
    fs::create_dir(scratch.data()).unwrap();
    fs::write(scratch.data().join("log-1"), OLD_LOG).unwrap();
    let before = persistence::read_state(scratch.data()).unwrap();
    let old_sessions = &before.state.blocks[SESSIONS];
    let old = &old_sessions.rows[SESSION];
    let StoredValue::String(token) = old.required_field("token").unwrap() else {
        panic!("fixture must have a plaintext token");
    };
    assert!(contains(OLD_LOG, token));
    let token = Token(token.clone());
    let now = before.committed_now;
    drop(reopen(&scratch, now));

    let after = persistence::read_state(scratch.data()).unwrap();
    assert_eq!(after.last_sequence, before.last_sequence + 1);
    assert_eq!(after.state.schema, App::schema_description());
    let migration_log =
        fs::read(scratch.data().join(format!("log-{}", after.last_sequence))).unwrap();
    assert!(!contains(&migration_log, &token.0));
    let old_jobs = &before.state.blocks["Timing.Jobs"];
    let jobs = &after.state.blocks["Timing.Jobs"];
    assert_eq!(jobs.rows, old_jobs.rows);
    assert_eq!(jobs.counter, old_jobs.counter);
    let sessions = &after.state.blocks[SESSIONS];
    assert_eq!(sessions.counter, old_sessions.counter);
    let row = &sessions.rows[SESSION];
    assert_eq!(row.field("token"), Ok(None));
    TokenHash::decode(row.required_field("tokenHash").unwrap(), &WireCx::default()).unwrap();
    for field in ["user", "expiresAt"] {
        assert_eq!(row.required_field(field), old.required_field(field));
    }

    let mut app = reopen(&scratch, now);
    let me = || MeInput {
        session: token.clone(),
    };
    assert!(matches!(app.me(now, 0, me()), Reply::Answered(_)));
    assert_eq!(app.sequences().durable, after.last_sequence);
    assert!(matches!(
        app.logout(
            now,
            0,
            LogoutInput {
                session: token.clone()
            }
        ),
        Reply::Answered(_)
    ));
    assert!(matches!(
        app.me(now, 0, me()),
        Reply::Failed("Unauthorized")
    ));
}
