use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
        .try_into()
        .unwrap()
}

fn key(issued: u64, nonce: u64) -> String {
    format!("{issued}.{nonce:032x}")
}

#[test]
fn retry_after_kill_during_sync_returns_the_durable_answer() {
    for durable in [true, false] {
        let scratch = Scratch::new("keyed-paused-sync");
        let mut seed = Server::spawn(
            &scratch,
            u64::MAX,
            Some(&setup_verifier()),
            OpenMode::CreateIfMissing,
        );
        let client = seed.ready(&scratch);
        register(&client);
        let cookie = client.post("/api/auth/login", None, credentials()).cookie();
        let anchor = client
            .post(
                "/api/threads/create",
                Some(&cookie),
                json!({"content": "Anchor"}),
            )
            .json;
        seed.kill();

        let mut server = paused_sync::paused_server(&scratch, durable);
        let addr = server.ready(&scratch).addr;
        let key = key(now(), 1);
        let input = json!({"parent": anchor["node"], "content": "A single reply"});
        thread::scope(|scope| {
            let writer = scope.spawn(|| {
                Client::new(addr)
                    .send_with_key(
                        "/api/threads/reply",
                        Some(&cookie),
                        Some(&input),
                        Some(&key),
                    )
                    .is_ok()
            });
            let deadline = Instant::now() + TEST_DEADLINE;
            while !scratch.0.join("syncing").exists() {
                assert!(Instant::now() < deadline, "keyed write did not reach sync");
                thread::sleep(Duration::from_millis(5));
            }
            server.kill();
            assert!(!writer.join().unwrap());
        });

        let mut restarted = Server::spawn(&scratch, u64::MAX, None, OpenMode::Existing);
        let client = restarted.ready(&scratch);
        let retried = client
            .send_with_key(
                "/api/threads/reply",
                Some(&cookie),
                Some(&input),
                Some(&key),
            )
            .unwrap()
            .ok();
        if durable {
            assert_eq!(retried.headers["idempotent-replayed"], "true");
            let replay = client
                .send_with_key("/api/threads/reply", None, Some(&input), Some(&key))
                .unwrap()
                .ok();
            assert_eq!(replay.headers["idempotent-replayed"], "true");
            assert_eq!(replay.json, retried.json);
        } else {
            assert!(!retried.headers.contains_key("idempotent-replayed"));
        }
        let answer = &retried.json;
        let thread = client
            .post(
                "/api/threads/get",
                None,
                json!({"conversation":anchor["conversation"]}),
            )
            .json;
        assert_eq!(thread["thread"].as_array().unwrap().len(), 2);
        assert_eq!(thread["thread"][1]["item"], answer["post"]);
        assert_eq!(thread["thread"][1]["node"], answer["node"]);
    }
}

#[test]
fn checkpoint_keeps_outcomes_and_pruning_survives_restart() {
    let scratch = Scratch::new("request-key-pruning");
    let mut server = Server::spawn(
        &scratch,
        1,
        Some(&setup_verifier()),
        OpenMode::CreateIfMissing,
    );
    let client = server.ready(&scratch);
    register(&client);
    let cookie = client.post("/api/auth/login", None, credentials()).cookie();
    let token = cookie.split_once('=').unwrap().1;
    let hour = 60 * 60 * 1000;
    let issued = now() - hour;
    let mut writes = Vec::new();
    for nonce in 1..=3 {
        let key = key(issued + nonce, nonce);
        let input = json!({"content": format!("Prunable {nonce}")});
        let answer = client
            .send_with_key(
                "/api/threads/create",
                Some(&cookie),
                Some(&input),
                Some(&key),
            )
            .unwrap()
            .ok()
            .json;
        writes.push((key, input, answer));
    }
    let (old_key, old_input, answer) = &writes[0];
    let snapshot_has_records = || {
        fs::read_dir(scratch.data())
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| {
                entry.file_name().to_string_lossy().starts_with("snap-")
                    && fs::read(entry.path())
                        .unwrap_or_default()
                        .windows(b"Prunable 3".len())
                        .any(|bytes| bytes == b"Prunable 3")
            })
    };
    let deadline = Instant::now() + TEST_DEADLINE;
    while !snapshot_has_records() {
        assert!(
            Instant::now() < deadline,
            "no checkpoint after keyed writes"
        );
        thread::sleep(Duration::from_millis(5));
    }
    server.kill();
    let mut restarted = Server::spawn(&scratch, u64::MAX, None, OpenMode::Existing);
    let client = restarted.ready(&scratch);
    let replay = client
        .send_with_key("/api/threads/create", None, Some(old_input), Some(old_key))
        .unwrap()
        .ok();
    assert_eq!(replay.headers["idempotent-replayed"], "true");
    assert_eq!(&replay.json, answer);

    restarted.kill();
    let mut command = Server::command(&scratch);
    command.env("FORUM_REQUEST_KEY_RETENTION_MS", (hour / 2).to_string());
    let mut restarted = Server::launch(command, &scratch, u64::MAX, None, OpenMode::Existing);
    let client = restarted.ready(&scratch);
    let expired = client
        .send_with_key(
            "/api/threads/create",
            Some(&cookie),
            Some(old_input),
            Some(old_key),
        )
        .unwrap();
    assert_eq!(expired.json, json!({"error":"RequestKeyExpired"}));
    let fresh = key(now(), 4);
    client
        .send_with_key(
            "/api/threads/create",
            Some(&cookie),
            Some(&json!({"content":"Prunes two"})),
            Some(&fresh),
        )
        .unwrap()
        .ok();
    restarted.kill();
    {
        let mut journal = persistence::open(scratch.data(), OpenMode::Existing).unwrap();
        let state = journal.load_state().unwrap().unwrap().state;
        let records = &state.blocks["$requesting.records"].rows;
        assert_eq!(records.len(), 2);
        for record in records.values() {
            let bytes = engine::wire::json::encode_exact(record).unwrap();
            assert!(
                !bytes
                    .windows(token.len())
                    .any(|window| window == token.as_bytes())
            );
        }
        assert!(
            state.blocks["$requesting.prunedThrough"]
                .singleton
                .is_some()
        );
    }
    for entry in fs::read_dir(scratch.data()).unwrap().filter_map(Result::ok) {
        if !entry.file_type().unwrap().is_file() {
            continue;
        }
        let bytes = fs::read(entry.path()).unwrap();
        for secret in writes.iter().map(|(key, _, _)| key).chain([&fresh]) {
            assert!(
                !bytes
                    .windows(secret.len())
                    .any(|window| window == secret.as_bytes())
            );
        }
    }
    let mut restarted = Server::spawn(&scratch, u64::MAX, None, OpenMode::Existing);
    let client = restarted.ready(&scratch);
    for (old_key, old_input, _) in &writes[..2] {
        let expired = client
            .send_with_key("/api/threads/create", None, Some(old_input), Some(old_key))
            .unwrap();
        assert_eq!(expired.json, json!({"error":"RequestKeyExpired"}));
    }
    let (kept_key, kept_input, answer) = &writes[2];
    let kept = client
        .send_with_key(
            "/api/threads/create",
            None,
            Some(kept_input),
            Some(kept_key),
        )
        .unwrap()
        .ok();
    assert_eq!(kept.headers["idempotent-replayed"], "true");
    assert_eq!(&kept.json, answer);
}
