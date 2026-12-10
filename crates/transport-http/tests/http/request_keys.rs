use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use hyper::Method;
use serde_json::json;
use transport_http::Settings;

use super::support::{Answered, FRONTEND, Server, post, register, run, send, settings};

async fn keyed(addr: SocketAddr, path: &str, key: &str, input: &str) -> Answered {
    send(
        addr,
        Method::POST,
        &format!("/api/{path}"),
        &[
            ("content-type", "application/json"),
            ("idempotency-key", key),
            ("origin", FRONTEND),
        ],
        input.to_owned(),
    )
    .await
}

#[test]
fn request_keys_serialize_replays_and_record_only_committed_outcomes() {
    run(async {
        let now = Arc::new(AtomicU64::new(1_000));
        let clock = Arc::clone(&now);
        let server = Server::start(
            Settings {
                clock: Box::new(move || clock.load(Ordering::Relaxed)),
                seed: Box::new(|| Ok(1)),
                request_key_retention: Duration::from_millis(100),
                ..settings()
            },
            Default::default(),
        );
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        let key = format!("1000.{:032x}", 1);
        let input = format!(r#"{{"author":{author},"body":"fail after"}}"#);
        let reordered = format!(r#"{{"body":"fail after","author":{author}}}"#);
        let (first, second) = tokio::join!(
            keyed(addr, "createPost", &key, &input),
            keyed(addr, "createPost", &key, &reordered),
        );
        assert_eq!(first.status, 200);
        assert_eq!(second.status, 200);
        let (fresh, replay) = if first.headers.contains_key("idempotent-replayed") {
            (second, first)
        } else {
            (first, second)
        };
        assert!(!fresh.headers.contains_key("idempotent-replayed"));
        assert_eq!(replay.headers["idempotent-replayed"], "true");
        assert_eq!(
            replay.headers["access-control-expose-headers"],
            "Idempotent-Replayed"
        );
        assert_eq!(replay.bytes, fresh.bytes);
        assert_eq!(post(addr, "postCount", json!({})).await.body, 1);
        assert_eq!(
            post(addr, "flowInputs", json!({})).await.body["after"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        keyed(addr, "createAnnouncement", &key, &input)
            .await
            .error(409, "RequestKeyReused");
        keyed(
            addr,
            "createPost",
            &key,
            &input.replace("fail after", "changed"),
        )
        .await
        .error(409, "RequestKeyReused");

        let retry = format!("1000.{:032x}", 2);
        keyed(addr, "discardAfterEnqueue", &retry, &input)
            .await
            .error(409, "DeliberateRejection");
        assert_eq!(post(addr, "postCount", json!({})).await.body, 1);
        let kept = input.replace("fail after", "kept");
        let committed = keyed(addr, "rejectAfterEnqueue", &retry, &kept).await;
        assert_eq!(
            committed.body,
            json!({"error":"DeliberateRejection","committed":true})
        );
        let replay = keyed(addr, "rejectAfterEnqueue", &retry, &kept).await;
        assert_eq!(replay.status, committed.status);
        assert!(!committed.headers.contains_key("idempotent-replayed"));
        assert_eq!(replay.headers["idempotent-replayed"], "true");
        assert_eq!(replay.bytes, committed.bytes);
        assert_eq!(post(addr, "postCount", json!({})).await.body, 2);

        for malformed in [
            "broken".into(),
            "1000.abc".into(),
            format!("301001.{:032x}", 3),
        ] {
            keyed(addr, "createPost", &malformed, &input)
                .await
                .error(400, "RequestKeyInvalid");
        }
        let issue = json!({"subject": author}).to_string();
        keyed(addr, "beginSession", &key, &issue)
            .await
            .error(400, "RequestKeyInvalid");
        let read = keyed(
            addr,
            "readPost",
            "broken",
            &json!({"post":fresh.body["post"]}).to_string(),
        )
        .await;
        assert_eq!(read.status, 200);
        assert_eq!(read.body["body"], "fail after");
        assert!(!read.headers.contains_key("idempotent-replayed"));

        now.store(1_101, Ordering::Relaxed);
        keyed(addr, "createPost", &key, &input)
            .await
            .error(409, "RequestKeyExpired");
        assert_eq!(post(addr, "postCount", json!({})).await.body, 2);
        server.finish().unwrap();
    });
}

#[test]
fn a_credential_answer_refuses_keys_without_a_cookie_binding() {
    use codegen_tests::blog::App;
    use engine::{Reply, RequestReply, Served, application::RequestKey, wire::json::decode};
    use transport_http::client_ts;

    run(async {
        let contract = super::support::routes::<App>("/api");
        let client = client_ts::<App>(&contract).unwrap();
        let (_, route) = client.split_once("  [\"beginSession\"]: {").unwrap();
        let (route, _) = route.split_once("\n  },").unwrap();
        assert!(!route.contains("requestKey"));
        let server = Server::launch(
            Settings {
                clock: Box::new(|| 1_000),
                ..settings()
            },
            contract,
            super::support::blog,
        );
        server.ready().await;
        let address = server.addr;
        let user = register(address, "ari").await;
        let input = json!({"subject": user});
        let key = format!("1000.{:032x}", 1);
        keyed(address, "beginSession", &key, &input.to_string())
            .await
            .error(400, "RequestKeyInvalid");

        let decoded = decode(input.to_string().as_bytes(), 1024).unwrap();
        let rejected = server
            .writer
            .run(move |app, now, seed| {
                let request = App::requests()
                    .iter()
                    .find(|request| request.name == "beginSession")
                    .unwrap();
                let key = RequestKey::parse(&key, now, 100, None, false).unwrap();
                request.run_keyed(app, (now, seed), &decoded, key)
            })
            .unwrap();
        assert_eq!(
            rejected,
            RequestReply::Fresh(Reply::Failed("RequestKeyInvalid"))
        );

        let response = post(address, "beginSession", input).await;
        assert!(
            response.body["token"]
                .as_str()
                .is_some_and(|token| !token.is_empty())
        );
        assert!(!response.headers.contains_key("set-cookie"));
        server.finish().unwrap();
    });
}
