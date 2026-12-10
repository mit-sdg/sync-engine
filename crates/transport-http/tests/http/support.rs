use std::{
    future::Future,
    io,
    net::SocketAddr,
    sync::{Arc, Condvar, LazyLock, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};

use codegen_tests::{
    Computing, accounting, blog, categorizing, flagging, posting, publishing, sessioning,
};
use engine::{
    Code, EntropyUnavailable, Fault, Reply, Request, Served, TraceId,
    application::AfterOutcome,
    wire::{Shape, Value, Wire, WireCx, object_from},
};
use http_body_util::{BodyExt, Full};
use hyper::{
    HeaderMap, Method, Request as HttpRequest, StatusCode, body::Bytes, client::conn::http1,
};
use hyper_util::rt::TokioIo;
use serde_json::{Value as Json, json};
use tokio::{net::TcpStream, sync::oneshot};
use transport_http::{Contract, ServeError, SessionCookie, Settings, WriterHandle, serve};

pub const PUBLIC: &str = "https://app.example";
pub const FRONTEND: &str = "https://frontend.example";
pub const SESSION: &str = "__Host-blog";
pub const WAIT: Duration = Duration::from_secs(10);
const LIFETIME: u64 = 60_000;

type Entropy = fn(&mut [u8]) -> Result<(), EntropyUnavailable>;

pub fn blog(now: u64, seed: u64, entropy: Entropy) -> Result<blog::App, Fault> {
    blog::App::start(
        blog::Initial {
            sessioning: sessioning::Initial {
                limits: sessioning::Limits {
                    session_lifetime: sessioning::values::Duration(LIFETIME),
                },
            },
        },
        blog::Concepts {
            accounting: accounting::Accounting,
            posting: posting::Posting,
            announcements: posting::Posting,
            publishing: publishing::Publishing,
            flagging: flagging::Flagging,
            sessioning: sessioning::Sessioning,
            topics: categorizing::Categorizing,
            computing: Computing,
        },
        now,
        seed,
        entropy,
        blog::StartOptions::default(),
    )
}

pub fn routes<A: Served>(base: &'static str) -> Contract {
    Contract::new(base).expose(A::requests().iter().map(|request| request.address))
}

pub fn contract() -> Contract {
    routes::<Fixture>("/api/")
        .session(SessionCookie {
            name: SESSION,
            input: "token",
            issue: "beginSession",
            token: "token",
            expiry: "expiresAt",
            clear: &["logout"],
        })
        .status("PostMissing", 404)
}

#[derive(Default)]
pub struct Gate {
    state: Mutex<(bool, bool)>,
    changed: Condvar,
}

impl Gate {
    pub fn hold(&self) {
        let mut state = self.state.lock().unwrap();
        state.0 = true;
        self.changed.notify_all();
        let (_state, timeout) = self
            .changed
            .wait_timeout_while(state, WAIT, |state| !state.1)
            .unwrap();
        assert!(!timeout.timed_out(), "test never released writer");
    }

    pub fn entered(&self) {
        let (_state, timeout) = self
            .changed
            .wait_timeout_while(self.state.lock().unwrap(), WAIT, |state| !state.0)
            .unwrap();
        assert!(!timeout.timed_out(), "writer never entered gate");
    }

    pub fn release(&self) {
        self.state.lock().unwrap().1 = true;
        self.changed.notify_all();
    }
}

#[derive(Default)]
pub struct Hooks {
    pub startup: Option<Arc<Gate>>,
    pub after_commit: Option<Arc<Gate>>,
    pub after: Option<Arc<Gate>>,
    pub panic: Option<Arc<Gate>>,
}

pub struct Fixture {
    app: blog::App,
    hooks: Hooks,
    after_inputs: Vec<Value>,
}

impl Fixture {
    pub fn blog(&mut self) -> &mut blog::App {
        &mut self.app
    }

    pub fn wire(&self) -> &WireCx {
        self.app.wire()
    }

    pub fn start(hooks: Hooks, now: u64, seed: u64, entropy: Entropy) -> Result<Self, Fault> {
        if let Some(gate) = &hooks.startup {
            gate.hold();
        }
        Ok(Self {
            app: blog(now, seed, entropy)?,
            hooks,
            after_inputs: Vec::new(),
        })
    }
}

fn request(name: &str) -> &'static Request<blog::App> {
    blog::App::requests()
        .iter()
        .find(|request| request.name == name)
        .unwrap()
}

type Answer = Reply<Value, Code>;

macro_rules! request {
    ($name:literal) => {
        request!($name, |app: &mut Fixture, now, seed, input| request($name)
            .run(&mut app.app, now, seed, input))
    };
    ($name:literal, $invoke:expr) => {{
        let source = request($name);
        Request::<Fixture>::write(
            source.name,
            source.address,
            source.errors,
            source.input.clone(),
            source.answer.clone(),
            $invoke,
        )
        .with_committed_errors(source.committed_errors)
        .with_request_keys(|app, time, input, key| {
            request($name).run_keyed(&mut app.app, time, input, key)
        })
    }};
}

macro_rules! read_request {
    ($name:literal) => {{
        let source = request($name);
        Request::<Fixture>::read(
            source.name,
            source.address,
            source.errors,
            source.input.clone(),
            source.answer.clone(),
            |app, now, input| (request($name).reader().unwrap())(&app.app, now, input),
        )
        .with_committed_errors(source.committed_errors)
    }};
}

fn begin_session(app: &mut Fixture, now: u64, seed: u64, input: &Value) -> Answer {
    match request("beginSession").run(&mut app.app, now, seed, input) {
        Reply::Answered(Value::Object(mut fields)) => {
            fields.push(("expiresAt".into(), Value::Integer((now + LIFETIME).into())));
            fields.push(("active".into(), Value::Bool(true)));
            Reply::Answered(Value::Object(fields))
        }
        other => other,
    }
}

fn session_user(app: &Fixture, now: u64, input: &Value) -> Answer {
    match (request("current").reader().unwrap())(&app.app, now, input) {
        Reply::Answered(value) if matches!(value.field("user"), Ok(None | Some(Value::Null))) => {
            Reply::Failed("Unauthorized")
        }
        reply => reply,
    }
}

fn logout(app: &mut Fixture, now: u64, seed: u64, input: &Value) -> Answer {
    if let Reply::Failed(code) = session_user(app, now, input) {
        return Reply::Failed(code);
    }
    let token = input
        .required_field("token")
        .and_then(|v| sessioning::values::Token::decode(v, app.wire()))
        .unwrap();
    app.app
        .without_reactions(now, seed, |direct| direct.sessioning.end(token))
        .unwrap();
    Reply::Answered(object_from([("ok", Value::Bool(true))]))
}

impl Served for Fixture {
    fn store_id(&self) -> Option<[u8; 16]> {
        self.app.store_id()
    }

    fn requests() -> &'static [Request<Self>] {
        static REQUESTS: LazyLock<Vec<Request<Fixture>>> = LazyLock::new(|| {
            let empty = || Shape::Row(Vec::new());
            let token = || sessioning::values::Token::shape();
            let session = || Shape::Row(vec![("token", token())]);
            vec![
                request!("register"),
                read_request!("resolveAccount"),
                request!("createPost", |app: &mut Fixture, now, seed, input| {
                    let reply = request("createPost").run(&mut app.app, now, seed, input);
                    if let Some(gate) = app.hooks.after_commit.take() {
                        gate.hold();
                    }
                    reply
                }),
                request!("renameAndReject"),
                request!("rejectAfterEnqueue"),
                request!("discardAfterEnqueue"),
                read_request!("usingCode"),
                request!("editPost"),
                read_request!("bodyOf"),
                read_request!("readPost"),
                request!("publish"),
                read_request!("feed"),
                read_request!("announcements"),
                request!("createAnnouncement"),
                read_request!("current"),
                request!("recordChoices"),
                Request::<Fixture>::read(
                    "setAnswer",
                    "setAnswer",
                    &[],
                    empty(),
                    Shape::Set(Box::new(Shape::Row(vec![
                        ("label", Shape::Text),
                        ("count", Shape::Integer),
                    ]))),
                    |_, _, _| Reply::Answered(Value::List(vec![])),
                ),
                Request::<Fixture>::read(
                    "decimalSetAnswer",
                    "decimalSetAnswer",
                    &[],
                    empty(),
                    Shape::Row(vec![
                        ("counts", Shape::Set(Box::new(Shape::Decimal))),
                        (
                            "items",
                            Shape::Set(Box::new(Shape::Row(vec![
                                ("label", Shape::Text),
                                ("amount", Shape::Row(vec![("count", Shape::Decimal)])),
                            ]))),
                        ),
                    ]),
                    |_, _, _| {
                        Reply::Answered(object_from([
                            ("counts", Value::List(vec![])),
                            ("items", Value::List(vec![])),
                        ]))
                    },
                ),
                Request::<Fixture>::write(
                    "unsafeChoices",
                    "unsafeChoices",
                    &[],
                    empty(),
                    request("recordChoices").answer.clone(),
                    |app, now, seed, _| {
                        request("recordChoices").run(
                            &mut app.app,
                            now,
                            seed,
                            &object_from([("choices", Value::List(vec![Value::Integer(1 << 53)]))]),
                        )
                    },
                ),
                Request::<Fixture>::write(
                    "beginSession",
                    "beginSession",
                    &[],
                    request("beginSession").input.clone(),
                    Shape::Row(vec![
                        ("token", token()),
                        ("expiresAt", Shape::Time),
                        ("active", Shape::Boolean),
                        (
                            "note",
                            Shape::Optional(Box::new(Shape::Nullable(Box::new(Shape::Text)))),
                        ),
                    ]),
                    begin_session,
                ),
                Request::<Fixture>::read(
                    "sessionUser",
                    "sessionUser",
                    &["Unauthorized"],
                    session(),
                    request("current").answer.clone(),
                    session_user,
                ),
                Request::<Fixture>::write(
                    "logout",
                    "logout",
                    &["Unauthorized"],
                    session(),
                    Shape::Row(vec![("ok", Shape::Boolean)]),
                    logout,
                ),
                Request::<Fixture>::write(
                    "issueText",
                    "issueText",
                    &[],
                    Shape::Row(vec![("name", Shape::Text), ("cookieToken", Shape::Text)]),
                    Shape::Row(vec![("session", Shape::Text), ("expiresAt", Shape::Time)]),
                    |app, now, seed, input| {
                        let Ok(token @ Value::String(_)) = input.required_field("cookieToken")
                        else {
                            return Reply::Failed("BadInput");
                        };
                        let Ok(name) = input.required_field("name") else {
                            return Reply::Failed("BadInput");
                        };
                        match request("register").run(
                            &mut app.app,
                            now,
                            seed,
                            &object_from([("name", name.clone())]),
                        ) {
                            Reply::Answered(_) => {}
                            other => return other,
                        }
                        Reply::Answered(object_from([
                            ("session", token.clone()),
                            ("expiresAt", Value::Integer((now + 1200).into())),
                        ]))
                    },
                ),
                Request::<Fixture>::read(
                    "readOnlyIssue",
                    "readOnlyIssue",
                    &["Rejected"],
                    Shape::Text,
                    Shape::Row(vec![("session", Shape::Text), ("expiresAt", Shape::Time)]),
                    |_, now, input| {
                        if input == &Value::String("reject".into()) {
                            return Reply::CommittedError("Rejected");
                        }
                        Reply::Answered(object_from([
                            ("session", input.clone()),
                            ("expiresAt", Value::Integer((now + 1200).into())),
                        ]))
                    },
                )
                .with_committed_errors(&["Rejected"]),
                Request::<Fixture>::read(
                    "optionalSession",
                    "optionalSession",
                    &[],
                    Shape::Row(vec![("session", Shape::Optional(Box::new(Shape::Text)))]),
                    Shape::Text,
                    |_, _, input| {
                        let result = match input.field("session") {
                            Ok(None) => "absent",
                            Ok(Some(Value::String(token))) => token,
                            _ => "unexpected",
                        };
                        Reply::Answered(Value::String(result.into()))
                    },
                ),
                Request::<Fixture>::read(
                    "flowInputs",
                    "flowInputs",
                    &[],
                    empty(),
                    Shape::Any,
                    |app, now, _| {
                        Reply::Answered(object_from([
                            ("now", Value::Integer(now.into())),
                            ("after", Value::List(app.after_inputs.clone())),
                        ]))
                    },
                ),
                Request::<Fixture>::read(
                    "traceExists",
                    "traceExists",
                    &[],
                    Shape::Any,
                    Shape::Boolean,
                    |app, _, input| {
                        let id = input
                            .required_field("id")
                            .ok()
                            .and_then(|id| u64::decode(id, app.wire()).ok())
                            .unwrap();
                        Reply::Answered(Value::Bool(app.trace(TraceId(id)).is_some()))
                    },
                ),
                Request::<Fixture>::read(
                    "echoDecimal",
                    "echoDecimal",
                    &[],
                    Shape::Decimal,
                    Shape::Decimal,
                    |app, _, input| match engine::wire::Decimal::decode(input, app.wire()) {
                        Ok(value) => Reply::Answered(value.encode(app.wire())),
                        Err(_) => Reply::Failed("BadInput"),
                    },
                ),
                Request::<Fixture>::read(
                    "largeReply",
                    "largeReply",
                    &[],
                    empty(),
                    Shape::Text,
                    |_, _, _| Reply::Answered(Value::String("a".repeat(16 * 1024 * 1024))),
                ),
                Request::<Fixture>::read(
                    "applicationError",
                    "applicationError",
                    &["Forbidden", "NotFound", "BadInput", "InternalError"],
                    Shape::Text,
                    Shape::Null,
                    |_, _, input| match input {
                        Value::String(code) if code == "Forbidden" => Reply::Failed("Forbidden"),
                        Value::String(code) if code == "NotFound" => Reply::Failed("NotFound"),
                        Value::String(code) if code == "InternalError" => {
                            Reply::Failed("InternalError")
                        }
                        _ => Reply::Failed("BadInput"),
                    },
                ),
                Request::<Fixture>::read(
                    "echo",
                    "echo",
                    &[],
                    Shape::Any,
                    Shape::Any,
                    |_, _, input| Reply::Answered(input.clone()),
                ),
                Request::<Fixture>::write(
                    "panic",
                    "panic",
                    &[],
                    empty(),
                    Shape::Null,
                    |app, _, _, _| {
                        if let Some(gate) = app.hooks.panic.take() {
                            gate.hold();
                        }
                        panic!("test writer bug")
                    },
                ),
                Request::<Fixture>::read(
                    "topicNames",
                    "topicNames",
                    &[],
                    empty(),
                    Shape::Any,
                    |app, now, _| {
                        Reply::Answered(app.app.topic_names(now).unwrap().encode(app.wire()))
                    },
                ),
                Request::<Fixture>::write(
                    "postCount",
                    "postCount",
                    &[],
                    empty(),
                    Shape::Integer,
                    |app, now, seed, _| {
                        let count = app
                            .app
                            .without_reactions(now, seed, |app| Ok(app.posting.posts().len()))
                            .unwrap();
                        Reply::Answered(Value::Integer(count as i128))
                    },
                ),
            ]
        });
        &REQUESTS
    }

    fn trace(&self, id: TraceId) -> Option<Fault> {
        self.app.trace(id)
    }

    fn has_pending_after(&self) -> bool {
        self.app.has_pending_after()
    }

    fn run_after_with(
        &mut self,
        mut next: impl FnMut(&mut engine::Store) -> Option<(u64, u64)>,
    ) -> Vec<AfterOutcome> {
        let gate = &mut self.hooks.after;
        let inputs = &mut self.after_inputs;
        self.app.run_after_with(|store| {
            if let Some(gate) = gate.take() {
                gate.hold();
            }
            let (now, seed) = next(store)?;
            inputs.push(Value::List(vec![
                Value::Integer(now.into()),
                Value::Integer(seed.into()),
            ]));
            Some((now, seed))
        })
    }
}

pub struct Server<A: Served> {
    pub addr: SocketAddr,
    pub writer: WriterHandle<A>,
    stop: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    result: mpsc::Receiver<Result<(), ServeError>>,
}

impl Server<Fixture> {
    pub fn start(settings: Settings<Fixture>, hooks: Hooks) -> Self {
        Self::launch(settings, contract(), move |now, seed, entropy| {
            Fixture::start(hooks, now, seed, entropy)
        })
    }
}

impl<A: Served> Server<A> {
    pub fn launch(
        mut settings: Settings<A>,
        contract: Contract,
        start: impl FnOnce(u64, u64, Entropy) -> Result<A, Fault> + Send + 'static,
    ) -> Self {
        let (listening, bound) = mpsc::sync_channel(1);
        let (stop, shutdown) = oneshot::channel();
        let (done, result) = mpsc::sync_channel(1);
        settings.bind = ([127, 0, 0, 1], 0).into();
        settings.on_listening =
            Box::new(move |addr, writer| listening.send((addr, writer)).unwrap());
        let thread = thread::spawn(move || {
            let result = serve(start, contract, settings, async {
                let _ = shutdown.await;
            });
            let _ = done.send(result);
        });
        let (addr, writer) = bound.recv_timeout(WAIT).unwrap();
        Self {
            addr,
            writer,
            stop: Some(stop),
            thread: Some(thread),
            result,
        }
    }

    pub async fn ready(&self) {
        tokio::time::timeout(WAIT, async {
            while get(self.addr, "/health/ready").await.status != 200 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
    }

    pub fn stop_accepting(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }

    pub fn finish(mut self) -> Result<(), ServeError> {
        self.stop_accepting();
        let result = self.result.recv_timeout(WAIT).unwrap();
        self.thread.take().unwrap().join().unwrap();
        result
    }
}

impl<A: Served> Drop for Server<A> {
    fn drop(&mut self) {
        self.stop_accepting();
    }
}

pub fn settings<A>() -> Settings<A> {
    Settings {
        public_origin: PUBLIC.into(),
        allowed_origins: vec![FRONTEND.into()],
        ..Settings::default()
    }
}

pub fn run(test: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(WAIT * 3, test).await.unwrap();
        });
}

#[derive(Debug)]
pub struct Answered {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Json,
    pub bytes: Bytes,
}

impl Answered {
    pub fn error(&self, status: u16, code: &str) {
        assert_eq!(self.status, status, "{self:?}");
        assert_eq!(self.body, json!({"error": code}), "{self:?}");
    }
}

pub async fn send(
    addr: SocketAddr,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    body: impl Into<Bytes>,
) -> Answered {
    let socket = TcpStream::connect(addr).await.unwrap();
    let (mut client, conn) = http1::handshake(TokioIo::new(socket)).await.unwrap();
    let connection = tokio::spawn(conn);
    let mut request = HttpRequest::builder()
        .method(method)
        .uri(path)
        .header("host", addr.to_string());
    for &(name, value) in headers {
        request = request.header(
            name,
            hyper::header::HeaderValue::from_bytes(value.as_bytes()).unwrap(),
        );
    }
    let response = client
        .send_request(request.body(Full::new(body.into())).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    assert_eq!(parts.headers["cache-control"], "private, no-store");
    assert_eq!(parts.headers["vary"], "Origin");
    connection.abort();
    Answered {
        status: parts.status,
        headers: parts.headers,
        body: if bytes.is_empty() {
            Json::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        },
        bytes,
    }
}

pub async fn get(addr: SocketAddr, path: &str) -> Answered {
    send(addr, Method::GET, path, &[], "").await
}

pub async fn post(addr: SocketAddr, path: &str, body: Json) -> Answered {
    send(
        addr,
        Method::POST,
        &format!("/api/{path}"),
        &[("content-type", "application/json")],
        body.to_string(),
    )
    .await
}

pub async fn register(addr: SocketAddr, name: &str) -> Json {
    let answer = post(addr, "register", json!({"name": name})).await;
    assert_eq!(answer.status, 200, "{answer:?}");
    answer.body["user"].clone()
}

pub async fn wait_closed(addr: SocketAddr) {
    tokio::time::timeout(WAIT, async {
        loop {
            match TcpStream::connect(addr).await {
                Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => break,
                Err(e) if e.kind() != io::ErrorKind::ConnectionReset => panic!("{e}"),
                _ => tokio::time::sleep(Duration::from_millis(5)).await,
            }
        }
    })
    .await
    .unwrap();
}
