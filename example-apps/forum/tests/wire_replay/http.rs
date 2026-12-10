use std::{
    error::Error,
    net::SocketAddr,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::sync_channel,
    },
    thread,
    time::{Duration, Instant},
};

use engine::{
    Request as AppRequest, Served,
    wire::{Shape, Value},
};
use http_body_util::{BodyExt, Full};
use hyper::{
    Method, Request,
    body::Bytes,
    client::conn::http1,
    header::{self, HeaderMap},
};
use hyper_util::rt::TokioIo;
use serde_json::{Number, Value as Json};
use tokio::{net::TcpStream, runtime::Runtime, sync::oneshot};
use transport_http::{ServeError, Settings, WriterHandle, serve};

use super::{
    JournalDirectory, Operation, SEED, START, Step, direct, start_journal_app,
    support::{check_numbers, wire, wire_shaped},
};
use crate::generated::App;

const COOKIE: &str = "__Host-forum";
const READY_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

pub(super) fn replay(steps: &[Step<'_>]) -> Result<Vec<String>, Box<dyn Error>> {
    let directory = JournalDirectory::new("http-replay");
    // The old store’s creation commit leaves the fixture’s users and posts to the replay.
    std::fs::write(
        directory.0.join("log-1"),
        include_bytes!("../fixtures/pre-relationship-shapes-store/creation.log"),
    )?;
    let differences = with_forum(Some(directory.0.clone()), |forum| forum.replay(steps))?;
    assert!(directory.0.join("before-migration-1").is_dir());
    Ok(differences)
}

fn with_forum<T>(
    data: Option<PathBuf>,
    test: impl FnOnce(&mut Forum) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let mut forum = Forum::start(data, Arc::new(AtomicU64::new(START)), Arc::default())?;
    let result = test(&mut forum);
    forum.server.stop()?;
    result
}

struct Server {
    stop: Option<oneshot::Sender<()>>,
    thread: Option<thread::JoinHandle<Result<(), ServeError>>>,
}

impl Server {
    fn stop(&mut self) -> Result<(), Box<dyn Error>> {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            thread.join().map_err(|_| "forum server panicked")??;
        }
        Ok(())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

struct Forum {
    server: Server,
    addr: SocketAddr,
    writer: WriterHandle<App>,
    client: Runtime,
    data: Option<PathBuf>,
    entropy: Arc<AtomicU64>,
    now: Arc<AtomicU64>,
}

impl Forum {
    fn start(
        data: Option<PathBuf>,
        now: Arc<AtomicU64>,
        entropy: Arc<AtomicU64>,
    ) -> Result<Self, Box<dyn Error>> {
        let (listening, bound) = sync_channel(1);
        let (stop, shutdown) = oneshot::channel::<()>();
        let clock = Arc::clone(&now);
        let draw = Arc::clone(&entropy);
        let journal = data
            .as_ref()
            .map(|path| persistence::open(path, persistence::OpenMode::CreateIfMissing))
            .transpose()?;
        let settings = Settings {
            bind: ([127, 0, 0, 1], 0).into(),
            test_only: crate::drivers::addresses().collect(),
            clock: Box::new(move || clock.load(Relaxed)),
            seed: Box::new(|| Ok(SEED)),
            on_listening: Box::new(move |addr, writer| {
                let _ = listening.send((addr, writer));
            }),
            ..Settings::default()
        };
        let thread = thread::spawn(move || {
            serve(
                |now, seed, _| {
                    start_journal_app(
                        now,
                        seed,
                        draw,
                        journal.map(|journal| journal as Box<dyn engine::persistence::Journal>),
                    )
                },
                crate::http(),
                settings,
                async {
                    let _ = shutdown.await;
                },
            )
        });
        let server = Server {
            stop: Some(stop),
            thread: Some(thread),
        };
        let (addr, writer) = bound.recv_timeout(READY_TIMEOUT)?;
        let client = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let forum = Self {
            server,
            addr,
            writer,
            client,
            data,
            entropy,
            now,
        };
        forum.wait_ready()?;
        Ok(forum)
    }

    fn restart(&mut self) -> Result<(), Box<dyn Error>> {
        self.server.stop()?;
        *self = Self::start(
            self.data.clone(),
            Arc::clone(&self.now),
            Arc::clone(&self.entropy),
        )?;
        Ok(())
    }

    fn wait_ready(&self) -> Result<(), Box<dyn Error>> {
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            let ready = self.send(Method::GET, "/health/ready", None, String::new())?;
            match ready.status {
                200 => return Ok(()),
                503 if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
                status => return Err(format!("forum readiness returned HTTP {status}").into()),
            }
        }
    }

    fn replay(&mut self, steps: &[Step<'_>]) -> Result<Vec<String>, Box<dyn Error>> {
        let answer = self.send(Method::POST, "/api/forum", None, "{}".into())?;
        let request = App::requests()
            .iter()
            .find(|request| request.address == "/forum")
            .ok_or("missing forum request")?;
        wire_shaped(&answer.body, &request.answer)?;
        let forum = answer
            .body
            .get("forum")
            .and_then(Json::as_str)
            .filter(|_| answer.status == 200)
            .ok_or_else(|| {
                format!(
                    "forum lookup returned HTTP {}: {}",
                    answer.status, answer.body
                )
            })?;
        let mut random = 17_u64;
        let mut restarts = 0;
        let differences = super::replay(steps, forum, &[], |step, now, _, input| {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            if random.is_multiple_of(7) {
                self.restart()
                    .map_err(|error| format!("restart failed: {error}"))?;
                restarts += 1;
            }
            let clock = Arc::clone(&self.now);
            if let Operation::Request(request) = step.operation {
                self.writer
                    .run(move |_, _, _| clock.store(now, Relaxed))
                    .map_err(|error| error.to_string())?;
                self.step(request, input, step, now)
                    .map_err(|error| error.to_string())
            } else {
                let target = step.target().to_owned();
                let input = input.clone();
                self.writer
                    .run(move |app, _, seed| {
                        clock.store(now, Relaxed);
                        direct::execute(app, &target, now, seed, &input)
                    })
                    .map_err(|error| error.to_string())?
            }
        });
        assert!(restarts > 0);
        Ok(differences)
    }

    fn step(
        &self,
        request: &AppRequest<App>,
        input: &Value,
        step: &Step<'_>,
        now: u64,
    ) -> Result<Value, Box<dyn Error>> {
        let mut body = json(input)?;
        // Each fixture names the actor's cookie explicitly, including deliberately stale tokens.
        let session = match body
            .as_object_mut()
            .and_then(|fields| fields.remove("session"))
        {
            Some(Json::String(token)) => Some(format!("{COOKIE}={token}")),
            Some(_) => return Err("fixture session must be text".into()),
            None => None,
        };
        let mut response = self.send(
            Method::POST,
            &format!("/api{}", request.address),
            session.as_deref(),
            body.to_string(),
        )?;
        let fixture_error = step.response.get("error").and_then(Json::as_str);
        let error = if matches!(
            step.id,
            "reactNoSession"
                | "profileGetMara"
                | "profileGetMara2"
                | "profileGetNoah"
                | "profileGetGhost"
                | "setBioNoSession"
                | "searchNoSession"
                | "pageProfile"
                | "editNoSession"
                | "unreadNoSession"
                | "isTrashedTrue"
                | "isTrashedFalse"
                | "isTrashedPurged"
                | "trashList1"
                | "trashListFinal"
                | "flagsForTarget"
                | "flagsForTargetAfter"
                | "tagCreateNoSession"
        ) {
            if fixture_error != Some("INVALID_INPUT") || session.is_some() {
                return Err("fixture no longer expects a missing-session translation".into());
            }
            Some("UNAUTHORIZED")
        } else {
            fixture_error
        };
        response.check_status(error)?;
        if error.is_some() {
            response.check_error_form(request)?;
        }

        if error.is_none() && request.name == "login" {
            let Shape::Row(answer) = &request.answer else {
                return Err("expected a row shape for login".into());
            };
            let visible = Shape::Row(
                answer
                    .iter()
                    .filter(|(name, _)| !matches!(*name, "session" | "expiresAt"))
                    .cloned()
                    .collect(),
            );
            wire_shaped(&response.body, &visible)?;
            let (token, age) = response.session()?;
            if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err("login cookie must contain a 32-byte hex token".into());
            }
            let token = token.to_owned();
            let fields = response
                .body
                .as_object_mut()
                .ok_or("login did not return an object")?;
            if fields.contains_key("session") || fields.contains_key("expiresAt") {
                return Err("login returned cookie fields in the JSON body".into());
            }
            // Restore these only in the fixture view so its existing references still resolve.
            let expiry = age
                .checked_mul(1000)
                .and_then(|millis| now.checked_add(millis))
                .ok_or("session expiry outside the fixture's time range")?;
            fields.insert("session".into(), Json::String(token));
            fields.insert("expiresAt".into(), Json::from(expiry));
        } else if (error.is_none() || response.body.get("committed") == Some(&Json::Bool(true)))
            && matches!(request.name, "logout" | "changePassword")
        {
            if response.session()? != ("", 0) {
                return Err("expected the session cookie to be cleared".into());
            }
        } else if response.headers.contains_key(header::SET_COOKIE) {
            return Err("unexpected Set-Cookie".into());
        }

        if let Some(error) = fixture_error {
            response.body["error"] = Json::String(error.into());
            return Ok(wire(&response.body));
        }
        Ok(wire_shaped(&response.body, &request.answer)?)
    }

    fn send(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        body: String,
    ) -> Result<Response, Box<dyn Error>> {
        self.client.block_on(async {
            tokio::time::timeout(REQUEST_TIMEOUT, async {
                let socket = TcpStream::connect(self.addr).await?;
                let (mut client, connection) = http1::handshake(TokioIo::new(socket)).await?;
                let connection = tokio::spawn(connection);
                let mut request = Request::builder()
                    .method(method)
                    .uri(path)
                    .header(header::HOST, self.addr.to_string())
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::CONNECTION, "close");
                if let Some(cookie) = cookie {
                    request = request.header(header::COOKIE, cookie);
                }
                let request = request.body(Full::new(Bytes::from(body)))?;
                let (parts, body) = client.send_request(request).await?.into_parts();
                let bytes = body.collect().await?.to_bytes();
                connection.await??;
                let body = serde_json::from_slice(&bytes)?;
                check_numbers(&body)?;
                Ok(Response {
                    status: parts.status.as_u16(),
                    headers: parts.headers,
                    body,
                })
            })
            .await?
        })
    }
}

struct Response {
    status: u16,
    headers: HeaderMap,
    body: Json,
}

impl Response {
    fn check_status(&self, expected_error: Option<&str>) -> Result<(), String> {
        let code = expected_error.map(|error| {
            if error == "INVALID_INPUT" {
                return String::from("BadInput");
            }
            error
                .split('_')
                .flat_map(|word| {
                    word.chars().enumerate().map(|(index, letter)| {
                        if index == 0 {
                            letter
                        } else {
                            letter.to_ascii_lowercase()
                        }
                    })
                })
                .collect()
        });
        let status = match code.as_deref() {
            None => 200,
            Some(
                "BadInput"
                | "InvalidBody"
                | "PasswordInvalidLength"
                | "UsernameInvalidChars"
                | "UsernameInvalidLength"
                | "ValidationFailed",
            ) => 400,
            Some("Unauthorized" | "InvalidCredentials") => 401,
            Some("Forbidden") => 403,
            Some("VerifierUnavailable") => 500,
            Some(code) if code.ends_with("NotFound") => 404,
            Some(_) => 409,
        };
        if self.status == status && self.body.get("error").and_then(Json::as_str) == code.as_deref()
        {
            Ok(())
        } else {
            Err(format!(
                "expected HTTP {status} {code:?}, got HTTP {} {}",
                self.status, self.body
            ))
        }
    }

    fn check_error_form(&self, request: &AppRequest<App>) -> Result<(), String> {
        let code = self.body["error"].as_str().ok_or("missing error code")?;
        if !request.errors.contains(&code) && !matches!(code, "BadInput" | "Unauthorized") {
            return Err(format!("error {code} is undeclared on {}", request.address));
        }
        let fields = self.body.as_object().ok_or("expected an error object")?;
        for (key, value) in fields {
            let allowed = match key.as_str() {
                "error" => true,
                "committed" => {
                    value == &Json::Bool(true)
                        && request.writes()
                        && request.committed_errors.contains(&code)
                }
                "at" => {
                    code == "BadInput"
                        && self.status == 400
                        && value.is_string()
                        && !fields.contains_key("committed")
                }
                _ => false,
            };
            if !allowed {
                return Err(format!("unexpected error field {key}: {value}"));
            }
        }
        Ok(())
    }

    fn session(&self) -> Result<(&str, u64), Box<dyn Error>> {
        let mut cookies = self.headers.get_all(header::SET_COOKIE).iter();
        let cookie = cookies.next().ok_or("missing Set-Cookie")?.to_str()?;
        if cookies.next().is_some() {
            return Err("expected a single Set-Cookie header".into());
        }
        let mut parts = cookie.split(';').map(str::trim);
        let token = parts
            .next()
            .and_then(|part| part.split_once('='))
            .filter(|(name, _)| *name == COOKIE)
            .map(|(_, token)| token)
            .ok_or("missing forum session cookie")?;
        let attributes: Vec<_> = parts.collect();
        for attribute in ["Path=/", "Secure", "HttpOnly", "SameSite=Strict"] {
            if !attributes.contains(&attribute) {
                return Err(format!("session cookie missing {attribute}").into());
            }
        }
        let age = attributes
            .iter()
            .find_map(|part| part.strip_prefix("Max-Age="))
            .ok_or("session cookie missing Max-Age")?
            .parse()?;
        Ok((token, age))
    }
}

fn json(value: &Value) -> Result<Json, &'static str> {
    Ok(match value {
        Value::Null => Json::Null,
        Value::Bool(value) => Json::Bool(*value),
        Value::Integer(value) => {
            Json::Number(Number::from_i128(*value).ok_or("integer outside JSON range")?)
        }
        Value::String(value) | Value::Decimal(value) => Json::String(value.clone()),
        Value::List(values) => Json::Array(values.iter().map(json).collect::<Result<_, _>>()?),
        Value::Object(fields) => Json::Object(
            fields
                .iter()
                .map(|(name, value)| Ok((name.clone(), json(value)?)))
                .collect::<Result<_, &str>>()?,
        ),
    })
}

#[test]
fn password_change_preserves_the_browser_session_until_it_succeeds() {
    use serde_json::json;

    with_forum(None, |forum| {
        forum.writer.run(|app, now, seed| {
            let input = wire(&json!({
                "username": "alice", "password": "password123",
                "email": "alice@example.com", "displayName": "Alice"
            }));
            direct::execute(app, "register-user", now, seed, &input)
        })??;

        // This jar models the forum's single cookie on one origin.
        let mut cookie = None;
        let mut post = |path: &str, body: Json| -> Result<Response, Box<dyn Error>> {
            let response = forum.send(Method::POST, path, cookie.as_deref(), body.to_string())?;
            if response.headers.contains_key(header::SET_COOKIE) {
                let (token, age) = response.session()?;
                cookie = (age != 0).then(|| format!("{COOKIE}={token}"));
            }
            Ok(response)
        };
        post(
            "/api/auth/login",
            json!({"username": "alice", "password": "password123"}),
        )?
        .check_status(None)?;
        post(
            "/api/auth/changePassword",
            json!({
                "oldPassword": "wrongpassword", "newPassword": "newpass456"
            }),
        )?
        .check_status(Some("INVALID_CREDENTIALS"))?;
        post("/api/auth/me", json!({}))?.check_status(None)?;
        let changed = post(
            "/api/auth/changePassword",
            json!({
                "oldPassword": "password123", "newPassword": "newpass456"
            }),
        )?;
        changed.check_status(None)?;
        assert_eq!(cookie, None);
        Ok(())
    })
    .unwrap();
}
