use std::{
    error::Error,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::sync_channel,
    },
    thread,
    time::{Duration, Instant},
};

use engine::{
    Request as AppRequest,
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
use transport_http::{Settings, WriterHandle, serve};

use super::{
    Operation, SEED, START, Step, direct, start_replay_app,
    support::{wire, wire_shaped},
};
use crate::generated::App;

const COOKIE: &str = "__Host-forum";
const READY_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

pub(super) fn replay(steps: &[Step<'_>]) -> Result<Vec<String>, Box<dyn Error>> {
    thread::scope(|scope| {
        let (listening, bound) = sync_channel(1);
        let (stop, shutdown) = oneshot::channel::<()>();
        let now = Arc::new(AtomicU64::new(START));
        let clock = Arc::clone(&now);
        let settings = Settings {
            bind: ([127, 0, 0, 1], 0).into(),
            clock: Box::new(move || clock.load(Relaxed)),
            seed: Box::new(|| Ok(SEED)),
            on_listening: Box::new(move |addr, writer| {
                let _ = listening.send((addr, writer));
            }),
            ..Settings::default()
        };
        let server = scope.spawn(move || {
            serve(
                |now, seed, _| start_replay_app(now, seed),
                crate::http(),
                settings,
                async {
                    let _ = shutdown.await;
                },
            )
        });
        let result = (|| {
            let (addr, writer) = bound.recv_timeout(READY_TIMEOUT)?;
            let client = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let forum = Forum {
                addr,
                writer,
                client,
                now,
            };
            forum.replay(steps)
        })();
        drop(stop);
        server.join().map_err(|_| "forum server panicked")??;
        result
    })
}

struct Forum {
    addr: SocketAddr,
    writer: WriterHandle<App>,
    client: Runtime,
    now: Arc<AtomicU64>,
}

impl Forum {
    fn replay(&self, steps: &[Step<'_>]) -> Result<Vec<String>, Box<dyn Error>> {
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            let ready = self.send(Method::GET, "/health/ready", None, String::new())?;
            match ready.status {
                200 => break,
                503 if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
                status => return Err(format!("forum readiness returned HTTP {status}").into()),
            }
        }
        let answer = self.send(Method::POST, "/api/forum", None, "{}".into())?;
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
        Ok(super::replay(steps, forum, &[], |step, now, _, input| {
            self.now.store(now, Relaxed);
            if let Operation::Request(request) = step.operation {
                self.step(request, input, step.response, now)
                    .map_err(|error| error.to_string())
            } else {
                let target = step.target().to_owned();
                let input = input.clone();
                self.writer
                    .run(move |app, now, seed| direct::execute(app, &target, now, seed, &input))
                    .map_err(|error| error.to_string())?
            }
        }))
    }

    fn step(
        &self,
        request: &AppRequest<App>,
        input: &Value,
        expected: &Json,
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
        let fixture_error = expected.get("error").and_then(Json::as_str);
        let error = if fixture_error == Some("INVALID_INPUT")
            && session.is_none()
            && matches!(&request.input, Shape::Row(fields) if fields.iter().any(|(name, shape)|
                *name == "session" && !matches!(shape, Shape::Optional(_) | Shape::Nullable(_))))
        {
            // Commons passes sessions as required input fields. HTTP treats absence as unauthenticated.
            Some("UNAUTHORIZED")
        } else {
            fixture_error
        };
        response.check_status(error)?;

        if error.is_none() && request.name == "login" {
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
        } else if (error == Some("UNAUTHORIZED")
            || (error.is_none() && matches!(request.name, "logout" | "changePassword")))
            && response.session()? != ("", 0)
        {
            return Err("expected the session cookie to be cleared".into());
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
                Ok(Response {
                    status: parts.status.as_u16(),
                    headers: parts.headers,
                    body: serde_json::from_slice(&bytes)?,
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
