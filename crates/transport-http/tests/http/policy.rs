use std::{
    future::pending,
    io::{Read, Write},
    net::TcpStream,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use hyper::Method;
use serde_json::{Value, json};
use transport_http::{ContractIssue, ServeError, SessionCookie, Settings, serve};

use super::support::*;

#[test]
fn contract_reports_every_mismatch_and_serve_refuses_it() {
    let session = || SessionCookie {
        name: "unsafe",
        input: "doesNotExist",
        issue: "register",
        token: "unknown",
        expiry: "user",
        clear: &["missingClear"],
    };
    let invalid = || {
        routes::<Fixture>("api?x")
            .session(session())
            .status("Misspelled", 200)
            .status("Misspelled", 409)
    };
    let error = invalid().check::<Fixture>().unwrap_err();
    assert_eq!(
        error.0,
        [
            ContractIssue::BasePath("api?x"),
            ContractIssue::CookieName("unsafe"),
            ContractIssue::TokenField("unknown"),
            ContractIssue::ExpiryField("user"),
            ContractIssue::MissingInput("doesNotExist"),
            ContractIssue::UnknownRequest("missingClear"),
            ContractIssue::UnknownCode("Misspelled"),
            ContractIssue::Status("Misspelled", 200),
            ContractIssue::UnknownCode("Misspelled"),
            ContractIssue::DuplicateStatus("Misspelled"),
        ]
    );
    assert_eq!(invalid().check::<Fixture>().unwrap_err(), error);
    assert!(matches!(
        serve(
            |now, seed, entropy| Fixture::start(Hooks::default(), now, seed, entropy),
            invalid(),
            settings(),
            pending()
        ),
        Err(ServeError::Contract(_))
    ));
    assert!(matches!(
        serve(
            blog,
            routes::<codegen_tests::blog::App>("/"),
            Settings {
                queue_size: 0,
                ..settings()
            },
            pending()
        ),
        Err(ServeError::Settings(_))
    ));
    assert!(matches!(
        serve(
            blog,
            routes::<codegen_tests::blog::App>("/"),
            Settings {
                public_origin: "https://app.example/path".into(),
                ..settings()
            },
            pending()
        ),
        Err(ServeError::Settings(_))
    ));
    assert!(contract().check::<Fixture>().is_ok());
}

#[test]
fn routes_blog_through_its_generated_registry() {
    run(async {
        let server = Server::launch(settings(), routes::<codegen_tests::blog::App>("/api"), blog);
        server.ready().await;
        let addr = server.addr;
        assert_eq!(register(addr, "ari").await, "Accounting.Users~1");
        for method in [Method::GET, Method::DELETE, Method::OPTIONS] {
            let answer = send(addr, method, "/api/register", &[], "").await;
            answer.error(405, "MethodNotAllowed");
            assert_eq!(answer.headers["allow"], "POST");
        }
        get(addr, "/register").await.error(404, "NotFound");
        get(addr, "/api/register/").await.error(404, "NotFound");
        post(addr, "missing", json!({}))
            .await
            .error(404, "NotFound");
        for headers in [
            vec![],
            vec![("content-type", "text/plain")],
            vec![
                ("content-type", "application/json"),
                ("content-type", "text/plain"),
            ],
        ] {
            send(addr, Method::POST, "/api/register", &headers, "{}")
                .await
                .error(415, "UnsupportedMediaType");
        }
        let response = send(
            addr,
            Method::POST,
            "/api/register?ignored=true",
            &[("content-type", "Application/JSON; charset=utf-8")],
            "{\"name\":\"bea\"}",
        )
        .await;
        assert_eq!(response.status, 200);
        assert_eq!(response.headers["content-type"], "application/json");
        assert!(!response.headers.contains_key("access-control-allow-origin"));
        server.finish().unwrap();
    });
}

#[test]
fn cors_uses_exact_origins_and_the_post_preflight() {
    run(async {
        let server = Server::start(
            Settings {
                cross_origin_credentials: true,
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let addr = server.addr;
        for origin in [
            "https://evil.example",
            "null",
            "https://app.example.evil",
            "https://app.example/",
        ] {
            let answer = send(
                addr,
                Method::POST,
                "/api/register",
                &[("origin", origin), ("content-type", "application/json")],
                "{\"name\":\"must not register\"}",
            )
            .await;
            answer.error(403, "Forbidden");
            assert!(!answer.headers.contains_key("access-control-allow-origin"));
        }
        send(
            addr,
            Method::POST,
            "/api/register",
            &[
                ("origin", PUBLIC),
                ("origin", FRONTEND),
                ("content-type", "application/json"),
            ],
            "{}",
        )
        .await
        .error(403, "Forbidden");
        let denied = send(
            addr,
            Method::OPTIONS,
            "/api/register",
            &[
                ("origin", "https://evil.example"),
                ("access-control-request-method", "POST"),
            ],
            "",
        )
        .await;
        denied.error(403, "Forbidden");
        let preflight = send(
            addr,
            Method::OPTIONS,
            "/api/register",
            &[
                ("origin", FRONTEND),
                ("access-control-request-method", "POST"),
                ("access-control-request-headers", "content-type"),
            ],
            "",
        )
        .await;
        assert_eq!(preflight.status, 204);
        assert_eq!(preflight.body, Value::Null);
        assert_eq!(preflight.headers["access-control-allow-origin"], FRONTEND);
        assert_eq!(
            preflight.headers["access-control-allow-credentials"],
            "true"
        );
        assert_eq!(preflight.headers["access-control-allow-methods"], "POST");
        assert_eq!(
            preflight.headers["access-control-allow-headers"],
            "Content-Type, Idempotency-Key"
        );
        send(
            addr,
            Method::OPTIONS,
            "/api/register",
            &[
                ("origin", FRONTEND),
                ("access-control-request-method", "DELETE"),
            ],
            "",
        )
        .await
        .error(405, "MethodNotAllowed");
        let response = send(
            addr,
            Method::POST,
            "/api/register",
            &[("origin", PUBLIC), ("content-type", "application/json")],
            "{\"name\":\"ari\"}",
        )
        .await;
        assert_eq!(response.body, json!({"user": "Accounting.Users~1"}));
        assert_eq!(response.headers["access-control-allow-origin"], PUBLIC);
        server.finish().unwrap();
    });
}

#[test]
fn sessions_issue_inject_and_clear() {
    run(async {
        for credentials in [false, true] {
            let now = Arc::new(AtomicU64::new(1000));
            let clock = now.clone();
            let server = Server::start(
                Settings {
                    cross_origin_credentials: credentials,
                    clock: Box::new(move || clock.load(Ordering::Relaxed)),
                    ..settings()
                },
                Hooks::default(),
            );
            server.ready().await;
            let addr = server.addr;
            let user = register(addr, "ari").await;
            let other = register(addr, "bea").await;
            let issue = post(addr, "beginSession", json!({"subject": user})).await;
            assert_eq!(issue.status, 200);
            assert_eq!(issue.body, json!({"active": true}));
            let issued = issue.headers["set-cookie"].to_str().unwrap();
            let (cookie, attributes) = issued.split_once(';').unwrap();
            assert!(cookie.starts_with(&format!("{SESSION}=")));
            assert_eq!(cookie.len(), SESSION.len() + 1 + 64);
            let flags = if credentials { "None" } else { "Strict" };
            assert_eq!(
                attributes,
                format!(" Max-Age=60; Path=/; Secure; HttpOnly; SameSite={flags}")
            );
            let cookies = format!(
                "broken; theme=café; nön-ascii=opaque; {SESSION}-old=ignored; {SESSION}=café; {cookie}"
            );
            let headers = [
                ("content-type", "application/json"),
                ("cookie", cookies.as_str()),
                ("origin", FRONTEND),
            ];
            let auth = send(addr, Method::POST, "/api/sessionUser", &headers, "{}").await;
            assert_eq!(auth.body, json!({"user": user}));
            assert_eq!(
                auth.headers
                    .contains_key("access-control-allow-credentials"),
                credentials
            );
            for input in ["{\"token\":null}", "{\"token\":[0]}"] {
                let answer = send(addr, Method::POST, "/api/sessionUser", &headers, input).await;
                answer.error(400, "BadInput");
                assert!(!answer.headers.contains_key("set-cookie"));
            }
            let repeated = format!("{cookie}; {cookie}");
            send(
                addr,
                Method::POST,
                "/api/sessionUser",
                &[("content-type", "application/json"), ("cookie", &repeated)],
                "{}",
            )
            .await
            .error(400, "BadInput");

            let other_post = post(
                addr,
                "createPost",
                json!({"author": other, "body": "bea's post"}),
            )
            .await
            .body["post"]
                .clone();
            send(
                addr,
                Method::POST,
                "/api/posts/publish",
                &headers,
                json!({"post":other_post}).to_string(),
            )
            .await
            .error(403, "Forbidden");
            send(
                addr,
                Method::POST,
                "/api/posts/publish",
                &headers,
                json!({"post":"Posting.Posts~999"}).to_string(),
            )
            .await
            .error(404, "PostMissing");

            let empty_cookie =
                format!("{SESSION}=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite={flags}");
            let logout = send(addr, Method::POST, "/api/logout", &headers, "{}").await;
            assert_eq!(logout.body, json!({"ok": true}));
            assert_eq!(logout.headers["set-cookie"], empty_cookie);
            let second = post(addr, "beginSession", json!({"subject": user})).await;
            assert_ne!(second.headers["set-cookie"], issue.headers["set-cookie"]);

            let unauthorized = send(addr, Method::POST, "/api/sessionUser", &headers, "{}").await;
            unauthorized.error(401, "Unauthorized");
            assert!(!unauthorized.headers.contains_key("set-cookie"));
            let stale_logout = send(addr, Method::POST, "/api/logout", &headers, "{}").await;
            stale_logout.error(401, "Unauthorized");
            assert_eq!(stale_logout.headers["set-cookie"], empty_cookie);
            let absent_logout = post(addr, "logout", json!({})).await;
            absent_logout.error(401, "Unauthorized");
            assert_eq!(absent_logout.headers["set-cookie"], empty_cookie);
            for cookie in ["theme=café".to_owned(), format!("{SESSION}=café")] {
                let unauthorized = send(
                    addr,
                    Method::POST,
                    "/api/sessionUser",
                    &[("content-type", "application/json"), ("cookie", &cookie)],
                    "{}",
                )
                .await;
                unauthorized.error(401, "Unauthorized");
                assert!(!unauthorized.headers.contains_key("set-cookie"));
            }
            let absent = post(addr, "sessionUser", json!({})).await;
            absent.error(401, "Unauthorized");
            assert!(!absent.headers.contains_key("set-cookie"));
            let live_cookie = second.headers["set-cookie"]
                .to_str()
                .unwrap()
                .split_once(';')
                .unwrap()
                .0;
            let headers = [
                ("cookie", live_cookie),
                ("content-type", "application/json"),
            ];
            now.store(60_999, Ordering::Relaxed);
            let still_valid = send(addr, Method::POST, "/api/sessionUser", &headers, "{}").await;
            assert_eq!(still_valid.body, json!({"user": user}));
            now.store(61_000, Ordering::Relaxed);
            let expired = send(addr, Method::POST, "/api/sessionUser", &headers, "{}").await;
            expired.error(401, "Unauthorized");
            assert!(!expired.headers.contains_key("set-cookie"));
            server.finish().unwrap();
        }
    });
}

#[test]
fn input_rejects_malformed_duplicate_deep_and_unsafe_numbers() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        let headers = [("content-type", "application/json")];
        let deep = format!("{}0{}", "[".repeat(65), "]".repeat(65));
        for body in [
            "",
            "{",
            "{\"a\":1,}",
            "[1,]",
            "{1:2}",
            "{}{}",
            "falsex",
            "\"\\ud800\"",
            "{\"a\":1,\"a\":2}",
            "{\"row\":[{\"a\":1,\"\\u0061\":2}]}",
            "9007199254740992",
            "-9007199254740992",
            "9.007199254740992e15",
            "9007199254740992.00",
            "1e99999999",
            "1e2",
            "0e-1000",
            "1.0",
            "-0.0",
            "01",
            "-01",
            r#"{"nested":[1.0]}"#,
            "1e-99999999",
            "01",
            "+1",
            "1.",
            "1e",
            "1e+-2",
            "1e--2",
            "1.25e-1",
            "9007199254740991.5",
            &deep,
        ] {
            send(
                server.addr,
                Method::POST,
                "/api/echo",
                &headers,
                body.to_owned(),
            )
            .await
            .error(400, "BadInput");
        }
        let answer = send(server.addr, Method::POST, "/api/echo", &headers,
            r#"{"numbers":[9007199254740991,-9007199254740991,125,-0],"present":null,"text":"\u0041"}"#).await;
        assert_eq!(
            answer.body,
            json!({"numbers":[9007199254740991i64,-9007199254740991i64,125,0],"present":null,"text":"A"})
        );
        let depth_limit = format!("{}0{}", "[".repeat(64), "]".repeat(64));
        assert_eq!(
            send(
                server.addr,
                Method::POST,
                "/api/echo",
                &headers,
                depth_limit
            )
            .await
            .status,
            200
        );
        server.finish().unwrap();
    });
}

#[test]
fn a_committed_error_clears_the_cookie_on_a_clear_route() {
    run(async {
        let contract = contract().session(SessionCookie {
            name: SESSION,
            input: "token",
            issue: "beginSession",
            token: "token",
            expiry: "expiresAt",
            clear: &["rejectAfterEnqueue"],
        });
        let server = Server::launch(settings(), contract, |now, seed, entropy| {
            Fixture::start(Hooks::default(), now, seed, entropy)
        });
        server.ready().await;
        let addr = server.addr;
        let user = register(addr, "ari").await;
        let rejected = post(
            addr,
            "rejectAfterEnqueue",
            json!({"author":user, "body":"Kept"}),
        )
        .await;
        assert_eq!(rejected.status, 409);
        assert_eq!(
            rejected.body,
            json!({"error":"DeliberateRejection","committed":true})
        );
        assert_eq!(
            rejected.headers["set-cookie"],
            format!("{SESSION}=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Strict")
        );
        server.finish().unwrap();
    });
}

#[test]
fn decoded_value_budget_counts_the_root_and_nested_values() {
    run(async {
        let server = Server::start(
            Settings {
                json_value_limit: 5,
                queue_size: 1,
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let addr = server.addr;
        let gate = Arc::new(Gate::default());
        let worker = {
            let writer = server.writer.clone();
            let gate = gate.clone();
            tokio::task::spawn_blocking(move || writer.run(move |_, _, _| gate.hold()))
        };
        gate.entered();
        let large = vec![0; 10_000];
        let rejected =
            tokio::time::timeout(WAIT / 2, post(addr, "echo", json!({"items":large}))).await;
        assert_eq!(get(addr, "/health/ready").await.status, 200);
        gate.release();
        worker.await.unwrap().unwrap();
        rejected.unwrap().error(400, "BadInput");
        let at_limit = json!({"items":[0,true,null]});
        let answer = post(addr, "echo", at_limit.clone()).await;
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body, at_limit);
        post(addr, "echo", json!({"items":[0,true,null,{}]}))
            .await
            .error(400, "BadInput");
        assert_eq!(get(addr, "/health/ready").await.status, 200);
        server.finish().unwrap();
    });
}

#[test]
fn http_11_requires_one_host_header() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        for host in ["", "Host: localhost\r\nHost: localhost\r\n"] {
            let mut socket = TcpStream::connect(server.addr).unwrap();
            socket.set_read_timeout(Some(WAIT)).unwrap();
            write!(
                socket,
                "GET /health/ready HTTP/1.1\r\n{host}Connection: close\r\n\r\n"
            )
            .unwrap();
            let mut response = String::new();
            socket.read_to_string(&mut response).unwrap();
            assert!(response.starts_with("HTTP/1.1 400"), "{response}");
        }
        assert_eq!(get(server.addr, "/health/ready").await.status, 200);
        server.finish().unwrap();
    });
}

#[test]
fn body_limits_and_deadlines_hold_on_the_http_stream() {
    run(async {
        let server = Server::start(
            Settings {
                body_limit: 16,
                body_timeout: Duration::from_millis(150),
                header_timeout: Duration::from_millis(150),
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let addr = server.addr;
        let content_type = [("content-type", "application/json")];
        let answer = send(
            addr,
            Method::POST,
            "/api/echo",
            &content_type,
            "\"012345678901234\"",
        )
        .await;
        answer.error(413, "PayloadTooLarge");
        assert_eq!(
            send(
                addr,
                Method::POST,
                "/api/echo",
                &content_type,
                "\"01234567890123\""
            )
            .await
            .status,
            200
        );
        let raw = |bytes: &[u8]| {
            let mut socket = TcpStream::connect(addr).unwrap();
            socket.set_read_timeout(Some(WAIT)).unwrap();
            socket.write_all(bytes).unwrap();
            let mut response = String::new();
            socket.read_to_string(&mut response).unwrap();
            response
        };
        let chunked = raw(b"POST /api/echo HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n8\r\n\"1234567\r\n9\r\n89012345\"\r\n0\r\n\r\n");
        assert!(
            chunked.contains("413 Payload Too Large") && chunked.contains("PayloadTooLarge"),
            "{chunked}"
        );
        let small = raw(b"POST /api/echo HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n1\r\n{\r\n1\r\n}\r\n0\r\n\r\n");
        assert!(small.starts_with("HTTP/1.1 200"), "{small}");

        let start = Instant::now();
        let slow_body = raw(b"POST /api/echo HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{");
        assert!(slow_body.contains("408 Request Timeout"), "{slow_body}");
        assert!(start.elapsed() >= Duration::from_millis(130));

        let start = Instant::now();
        let slow_header = raw(b"POST /api/echo HTTP/1.1\r\nHost: local");
        assert!(
            slow_header.is_empty() || slow_header.contains("408"),
            "{slow_header}"
        );
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_millis(130), "{elapsed:?}");
        assert_eq!(get(addr, "/health/live").await.status, 200);
        server.finish().unwrap();
    });
}

#[test]
fn deterministic_random_and_mutated_bodies_leave_the_server_healthy() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        let mut state = 123_456_789_u32;
        let mut random = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        for index in 0..384 {
            let mut bytes = if index % 2 == 0 {
                (0..random() % 128)
                    .map(|_| random() as u8)
                    .collect::<Vec<_>>()
            } else {
                let mut valid =
                    br#"{"flag":true,"list":[1,{"x":"value"}],"name":"example"}"#.to_vec();
                for _ in 0..random() % 5 {
                    let offset = random() as usize % valid.len();
                    valid[offset] = random() as u8;
                }
                valid
            };
            if index % 3 == 0 {
                bytes.extend(b"\x00");
            }
            let answer = send(
                server.addr,
                Method::POST,
                "/api/echo",
                &[("content-type", "application/json")],
                bytes,
            )
            .await;
            assert!(matches!(answer.status.as_u16(), 200 | 400), "{answer:?}");
        }
        assert_eq!(get(server.addr, "/health/ready").await.status, 200);
        server.finish().unwrap();
    });
}

#[test]
fn text_cookie_round_trips_and_never_issues_invalid_cookie_values() {
    run(async {
        let contract = routes::<Fixture>("/api").session(SessionCookie {
            name: SESSION,
            input: "session",
            issue: "issueText",
            token: "session",
            expiry: "expiresAt",
            clear: &[],
        });
        let server = Server::launch(settings(), contract, |now, seed, entropy| {
            Fixture::start(Hooks::default(), now, seed, entropy)
        });
        server.ready().await;
        let addr = server.addr;
        let issued = post(
            addr,
            "issueText",
            json!({"name":"ari","cookieToken":"text-token"}),
        )
        .await;
        assert_eq!(issued.status, 200);
        assert_eq!(issued.body, json!({}));
        let cookie = issued.headers["set-cookie"].to_str().unwrap();
        assert_eq!(
            cookie,
            "__Host-blog=text-token; Max-Age=2; Path=/; Secure; HttpOnly; SameSite=Strict"
        );
        let injected = send(
            addr,
            Method::POST,
            "/api/optionalSession",
            &[
                ("content-type", "application/json"),
                ("cookie", cookie.split_once(';').unwrap().0),
            ],
            "{}",
        )
        .await;
        assert_eq!(injected.body, "text-token");
        assert_eq!(
            post(addr, "optionalSession", json!({})).await.body,
            "absent"
        );
        for (name, token) in [
            ("invalid", "text-token; Domain=example".to_owned()),
            ("oversized", "a".repeat(4096)),
        ] {
            let invalid = post(addr, "issueText", json!({"name":name,"cookieToken":token})).await;
            assert_eq!(invalid.status, 500);
            assert_eq!(invalid.body["error"], "InternalError");
            assert_eq!(invalid.body["committed"], true);
            assert!(invalid.body["trace"].as_str().unwrap().starts_with("http-"));
            assert!(!invalid.headers.contains_key("set-cookie"));
            let lookup = post(addr, "auth/resolve", json!({"username":name})).await;
            assert!(
                lookup.body["user"]
                    .as_str()
                    .unwrap()
                    .starts_with("Accounting.Users~")
            );
        }
        server.finish().unwrap();
    });
}

#[test]
fn read_only_requests_never_report_committed() {
    run(async {
        let contract = routes::<Fixture>("/api").session(SessionCookie {
            name: SESSION,
            input: "session",
            issue: "readOnlyIssue",
            token: "session",
            expiry: "expiresAt",
            clear: &[],
        });
        let server = Server::launch(
            Settings {
                clock: Box::new(|| (1 << 53) + 1),
                ..settings()
            },
            contract,
            |now, seed, entropy| Fixture::start(Hooks::default(), now, seed, entropy),
        );
        server.ready().await;
        let addr = server.addr;
        for (route, input) in [("readOnlyIssue", json!("")), ("flowInputs", json!({}))] {
            let fault = post(addr, route, input).await;
            assert_eq!(fault.status, 500, "{route}");
            assert_eq!(fault.body["error"], "InternalError");
            assert!(fault.body["trace"].as_str().unwrap().starts_with("http-"));
            assert!(fault.body.get("committed").is_none());
            assert!(!fault.headers.contains_key("set-cookie"));
        }

        let rejected = post(addr, "readOnlyIssue", json!("reject")).await;
        assert_eq!(rejected.status, 409);
        assert_eq!(rejected.body, json!({"error":"Rejected"}));
        server.finish().unwrap();
    });
}

#[test]
fn default_body_limit_accepts_one_mebibyte_and_rejects_larger_bodies() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        let addr = server.addr;
        let headers = [("content-type", "application/json")];
        let payload = format!("\"{}\"", "a".repeat(1024 * 1024 - 2));
        let oversized = format!("{payload}{}", " ".repeat(1024 * 1024));
        send(addr, Method::POST, "/api/echo", &headers, oversized)
            .await
            .error(413, "PayloadTooLarge");
        let answer = send(addr, Method::POST, "/api/echo", &headers, payload).await;
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body.as_str().unwrap().len(), 1024 * 1024 - 2);
        server.finish().unwrap();
    });
}

#[test]
fn configured_origins_must_match_browser_serialization() {
    for (setting, expected) in [
        ("HTTPS://forum.example", "https://forum.example"),
        ("https://Forum.Example", "https://forum.example"),
        ("https://forum.example:443", "https://forum.example"),
        ("http://forum.example:80", "http://forum.example"),
        ("https://forum.example:00444", "https://forum.example:444"),
        ("http://[0:0::1]", "http://[::1]"),
    ] {
        for public in [true, false] {
            let mut settings = settings();
            if public {
                settings.public_origin = setting.into();
            } else {
                settings.allowed_origins = vec![setting.into()];
            }
            settings.on_listening = Box::new(|_, _| panic!("invalid origin started listening"));
            let error = serve(
                blog,
                routes::<codegen_tests::blog::App>("/api"),
                settings,
                std::future::ready(()),
            )
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("Configured origin must be {expected}")
            );
        }
    }
}

#[test]
fn settings_reject_invalid_origins_limits_and_deadlines_before_listening() {
    let reject = |settings| {
        assert!(matches!(
            serve(
                blog,
                routes::<codegen_tests::blog::App>("/api"),
                settings,
                std::future::ready(())
            ),
            Err(ServeError::Settings(_))
        ));
    };
    for origin in [
        "https://example.test:abc",
        "https://example.test:99999",
        "https://example.test:",
        "https://example.test:+80",
        "https://*.example",
        "https://[bad]",
        "https://user@example.test",
        "https://",
        "ftp://example.test",
    ] {
        reject(Settings {
            allowed_origins: vec![origin.into()],
            ..settings()
        });
    }
    for invalid in [
        Settings {
            connection_limit: 0,
            ..settings()
        },
        Settings {
            body_limit: 0,
            ..settings()
        },
        Settings {
            json_value_limit: 0,
            ..settings()
        },
        Settings {
            response_timeout: Duration::ZERO,
            ..settings()
        },
        Settings {
            queue_size: usize::MAX,
            ..settings()
        },
        Settings {
            header_timeout: Duration::MAX,
            ..settings()
        },
        Settings {
            body_timeout: Duration::MAX,
            ..settings()
        },
        Settings {
            queue_timeout: Duration::MAX,
            ..settings()
        },
        Settings {
            queue_timeout: Duration::ZERO,
            ..settings()
        },
    ] {
        reject(invalid);
    }
    run(async {
        let configured = "http://[::1]:65535";
        let server = Server::start(
            Settings {
                public_origin: configured.into(),
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let answer = send(
            server.addr,
            Method::GET,
            "/health/live",
            &[("origin", configured)],
            "",
        )
        .await;
        assert_eq!(answer.headers["access-control-allow-origin"], configured);
        server.finish().unwrap();
    });
}

#[test]
fn overrides_apply_only_to_application_error_codes() {
    run(async {
        let contract = contract()
            .status("NotFound", 410)
            .status("Forbidden", 451)
            .status("BadInput", 422)
            .status("Unauthorized", 418);
        let server = Server::launch(settings(), contract, |now, seed, entropy| {
            Fixture::start(Hooks::default(), now, seed, entropy)
        });
        server.ready().await;
        let addr = server.addr;
        for (code, status) in [("NotFound", 410), ("Forbidden", 451), ("BadInput", 422)] {
            post(addr, "applicationError", json!(code))
                .await
                .error(status, code);
        }
        get(addr, "/api/missing").await.error(404, "NotFound");
        send(
            addr,
            Method::GET,
            "/health/live",
            &[("origin", "https://evil.example")],
            "",
        )
        .await
        .error(403, "Forbidden");
        send(
            addr,
            Method::POST,
            "/api/echo",
            &[("content-type", "application/json")],
            "{",
        )
        .await
        .error(400, "BadInput");
        post(addr, "sessionUser", json!({}))
            .await
            .error(401, "Unauthorized");
        send(
            addr,
            Method::POST,
            "/api/sessionUser",
            &[
                ("content-type", "application/json"),
                ("cookie", &format!("__Host-blog={}", "00".repeat(32))),
            ],
            "{}",
        )
        .await
        .error(418, "Unauthorized");
        server.finish().unwrap();
    });
}

#[test]
fn exact_decimal_strings_round_trip_and_json_numbers_are_safe_integers() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        let addr = server.addr;
        let tiny = format!("0.{}1", "0".repeat(1024));
        let large = format!("{}.5", "9".repeat(1024));
        for (decimal, expected) in [
            (json!(&tiny), tiny.as_str()),
            (json!(&large), large.as_str()),
            (json!("9007199254740991.5"), "9007199254740991.5"),
            (json!("12.50"), "12.5"),
            (json!(42), "42"),
        ] {
            let answer = post(addr, "echoDecimal", decimal).await;
            assert_eq!(answer.status, 200);
            assert_eq!(answer.body, expected);
        }
        post(addr, "echoDecimal", json!("1e-1000"))
            .await
            .error(400, "BadInput");
        let object = json!({"$serde_json::private::Number": "123"});
        assert_eq!(post(addr, "echo", object.clone()).await.body, object);
        send(
            addr,
            Method::POST,
            "/api/echoDecimal",
            &[("content-type", "application/json")],
            "900719925474099100000000000000e-14",
        )
        .await
        .error(400, "BadInput");
        server.finish().unwrap();
    });
}

#[test]
fn noncredentialed_cors_reflects_origin_on_post_and_preflight() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        for (method, status) in [(Method::OPTIONS, 204), (Method::POST, 200)] {
            let answer = send(
                server.addr,
                method,
                "/api/echo",
                &[
                    ("origin", FRONTEND),
                    ("access-control-request-method", "POST"),
                    ("content-type", "application/json"),
                ],
                "{}",
            )
            .await;
            assert_eq!(answer.status, status);
            assert_eq!(answer.headers["access-control-allow-origin"], FRONTEND);
            assert!(
                !answer
                    .headers
                    .contains_key("access-control-allow-credentials")
            );
        }
        server.finish().unwrap();
    });
}
