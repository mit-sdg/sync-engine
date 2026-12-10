use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use engine::{
    Code, Reply, RequestEnd, RequestReply, Served,
    application::{REQUEST_KEY_EXPIRED, REQUEST_KEY_INVALID, REQUEST_KEY_REUSED},
    wire::{Value, json},
};
use http_body_util::BodyExt;
use hyper::{
    HeaderMap, Method, Request as HttpRequest, Response, StatusCode, Version,
    body::{Body as _, Incoming},
    header::{self, HeaderValue},
};
use tokio::time;

use crate::{
    RunError, SessionCookie, WriterHandle,
    contract::{Checked, CookieAction, Route},
    log::Log,
    response::{Answer, Body, RequestLog, Trace},
    session,
    writer::{DispatchError, Finished, KeyInput},
};

#[derive(Debug)]
pub(crate) struct UnknownCommit;

impl std::fmt::Display for UnknownCommit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("unknown commit outcome")
    }
}

impl std::error::Error for UnknownCommit {}

pub(crate) struct Http<A: 'static> {
    pub contract: Checked<A>,
    pub session: Option<SessionCookie>,
    pub origins: Vec<HeaderValue>,
    pub credentials: bool,
    pub body_limit: usize,
    pub json_value_limit: usize,
    pub body_timeout: Duration,
    pub request_key_retention: u64,
    pub queue_timeout: Duration,
    pub writer: WriterHandle<A>,
    pub trace: AtomicU64,
    pub log: Log,
}

impl<A: Served> Http<A> {
    pub async fn handle(
        &self,
        request: HttpRequest<Incoming>,
    ) -> Result<Response<Body>, UnknownCommit> {
        let (parts, body) = request.into_parts();
        let method = &parts.method;
        let path = parts.uri.path();
        let log = RequestLog::new(&self.log, method, path);
        let mut origins = parts.headers.get_all(header::ORIGIN).iter();
        let origin = origins.next();
        let allowed =
            origins.next().is_none() && origin.is_none_or(|origin| self.origins.contains(origin));
        let mut codings = parts.headers.get_all(header::TRANSFER_ENCODING).iter();
        let coding = codings.next();
        let invalid_host = parts.version == Version::HTTP_11
            && one_header(&parts.headers, header::HOST)
                .is_none_or(|host| host.is_empty() || host.as_bytes().contains(&b','));
        let mut answer = if invalid_host
            || coding.is_some_and(|coding| !coding.as_bytes().eq_ignore_ascii_case(b"chunked"))
            || codings.next().is_some()
        {
            bad_input().close()
        } else if allowed {
            self.route(method, path, &parts.headers, origin.is_some(), body)
                .await?
        } else {
            reject_upload(StatusCode::FORBIDDEN, "Forbidden", &body)
        };
        answer.headers(origin.filter(|_| allowed), self.credentials);
        Ok(log.finish(answer))
    }

    async fn route(
        &self,
        method: &Method,
        path: &str,
        headers: &HeaderMap,
        has_origin: bool,
        body: Incoming,
    ) -> Result<Answer, UnknownCommit> {
        if method == Method::GET || method == Method::HEAD {
            match path {
                "/health/live" => return Ok(Answer::json(StatusCode::OK, b"{}".as_slice())),
                "/health/ready" => {
                    return Ok(if self.ready() {
                        Answer::json(StatusCode::OK, b"{}".as_slice())
                    } else {
                        Answer::error(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", false)
                    });
                }
                _ => {}
            }
        }
        let Some(route) = self.contract.route(path) else {
            return Ok(reject_upload(StatusCode::NOT_FOUND, "NotFound", &body));
        };
        if method == Method::OPTIONS
            && has_origin
            && one_header(headers, header::ACCESS_CONTROL_REQUEST_METHOD)
                .is_some_and(|method| method == "POST")
        {
            return Ok(Answer::preflight());
        }
        if method != Method::POST {
            let mut answer =
                reject_upload(StatusCode::METHOD_NOT_ALLOWED, "MethodNotAllowed", &body);
            answer.header(header::ALLOW, "POST");
            return Ok(answer);
        }
        if !one_header(headers, header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| {
                value
                    .split(';')
                    .next()
                    .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))
            })
        {
            return Ok(reject_upload(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "UnsupportedMediaType",
                &body,
            ));
        }
        if let Err(error) = self.writer.available() {
            return Ok(self.unavailable(error));
        }
        let bytes = match tokio::time::timeout(self.body_timeout, read_body(body, self.body_limit))
            .await
        {
            Ok(Ok(bytes)) => bytes,
            Ok(Err(BodyError::TooLarge)) => {
                return Ok(
                    Answer::error(StatusCode::PAYLOAD_TOO_LARGE, "PayloadTooLarge", false).close(),
                );
            }
            Ok(Err(BodyError::Read)) => return Ok(bad_input().close()),
            Err(_) => {
                return Ok(
                    Answer::error(StatusCode::REQUEST_TIMEOUT, "RequestTimeout", false).close(),
                );
            }
        };
        let Some(mut input) = json::decode(&bytes, self.json_value_limit) else {
            return Ok(bad_input());
        };
        drop(bytes);
        let key_header = header::HeaderName::from_static("idempotency-key");
        let mut key = if route.request.writes() && headers.contains_key(&key_header) {
            let text = one_header(headers, key_header).and_then(|value| value.to_str().ok());
            match text {
                Some(text) if route.takes_request_key() => Some(KeyInput {
                    text: text.into(),
                    retention: self.request_key_retention,
                    session_field: self
                        .session
                        .as_ref()
                        .filter(|_| route.session.is_some())
                        .map(|binding| binding.input),
                    missing_session: false,
                }),
                _ => return Ok(self.application_error(REQUEST_KEY_INVALID)),
            }
        } else {
            None
        };
        if let Some(binding) = &self.session
            && let Some(policy) = &route.session
            && let Err(code) = session::inject(binding, policy, headers, &mut input)
        {
            match (code, &mut key, &mut input) {
                ("Unauthorized", Some(key), Value::Object(fields)) => {
                    key.missing_session = true;
                    fields.push((binding.input.into(), Value::String(String::new())));
                }
                ("Unauthorized", _, _) => {
                    return Ok(Answer::error(StatusCode::UNAUTHORIZED, code, false)
                        .cookie(self.clear_cookie(route)));
                }
                _ => return Ok(bad_input()),
            }
        }
        let Some(deadline) = time::Instant::now().checked_add(self.queue_timeout) else {
            return Ok(self.transport_fault(false));
        };
        let finished = match self
            .writer
            .dispatch(route.request, input, key, deadline)
            .await
        {
            Ok(finished) => finished,
            Err(DispatchError::Admission(error)) => return Ok(self.unavailable(error)),
            Err(DispatchError::DurableCommit) => {
                return Ok(self.transport_fault(true).cookie(self.clear_cookie(route)));
            }
            Err(DispatchError::UnknownCommit) => return Err(UnknownCommit),
        };
        Ok(self.render(route, finished))
    }

    pub fn ready(&self) -> bool {
        self.writer.available().is_ok()
    }

    fn unavailable(&self, error: RunError) -> Answer {
        if error == RunError::Stopped {
            self.transport_fault(false)
        } else {
            Answer::error(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", false)
        }
    }

    fn render(&self, route: &Route<A>, finished: Finished) -> Answer {
        let reply = match finished.reply {
            RequestReply::Fresh(reply) => reply,
            RequestReply::Replayed(RequestEnd::Answer(answer)) => {
                return Answer::json(StatusCode::OK, answer).replayed();
            }
            RequestReply::Replayed(RequestEnd::CommitError(code)) => {
                return Answer::error(self.contract.error_status(&code), code, true).replayed();
            }
        };
        let binding = self.session.as_ref();
        let writes = route.request.writes();
        let cleared = match reply {
            Reply::Answered(_) | Reply::CommittedError(_) | Reply::Failed("Unauthorized") => {
                self.clear_cookie(route)
            }
            _ => None,
        };
        let (answer, issued) = match reply {
            Reply::Answered(mut value) => {
                let mut cookie = None;
                if let Some(binding) = binding
                    && matches!(route.cookie, CookieAction::Issue)
                {
                    cookie = session::issue(binding, &mut value, finished.now, self.credentials);
                    if cookie.is_none() {
                        return self.transport_fault(writes).cookie(cleared);
                    }
                }
                let Some(bytes) = json::encode(&value) else {
                    return self.transport_fault(writes).cookie(cleared);
                };
                (Answer::json(StatusCode::OK, bytes), cookie)
            }
            Reply::Failed(code) => (self.application_error(code), None),
            Reply::CommittedError(code) => (
                Answer::error(self.contract.error_status(code), code, writes),
                None,
            ),
            Reply::Faulted(trace) => (Answer::fault(Trace::Engine(trace), false), None),
        };
        answer.cookie(cleared.or(issued))
    }

    fn clear_cookie(&self, route: &Route<A>) -> Option<HeaderValue> {
        self.session
            .as_ref()
            .filter(|_| matches!(route.cookie, CookieAction::Clear))
            .and_then(|binding| session::clear(binding, self.credentials))
    }

    fn application_error(&self, code: Code) -> Answer {
        let status = match code {
            "InternalError" => return self.transport_fault(false),
            REQUEST_KEY_INVALID => StatusCode::BAD_REQUEST,
            REQUEST_KEY_EXPIRED | REQUEST_KEY_REUSED => StatusCode::CONFLICT,
            _ => self.contract.error_status(code),
        };
        Answer::error(status, code, false)
    }

    fn transport_fault(&self, committed: bool) -> Answer {
        let id = self.trace.fetch_add(1, Ordering::Relaxed);
        Answer::fault(Trace::Transport(id), committed)
    }
}

fn bad_input() -> Answer {
    Answer::error(StatusCode::BAD_REQUEST, "BadInput", false)
}

fn reject_upload(status: StatusCode, code: Code, body: &Incoming) -> Answer {
    let answer = Answer::error(status, code, false);
    if body.is_end_stream() {
        answer
    } else {
        answer.close()
    }
}

fn one_header(headers: &HeaderMap, name: header::HeaderName) -> Option<&HeaderValue> {
    let mut values = headers.get_all(name).iter();
    values.next().filter(|_| values.next().is_none())
}

enum BodyError {
    TooLarge,
    Read,
}

async fn read_body(mut body: Incoming, limit: usize) -> Result<Vec<u8>, BodyError> {
    if body.size_hint().lower() > limit as u64 {
        return Err(BodyError::TooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| BodyError::Read)?;
        if let Ok(chunk) = frame.into_data() {
            if chunk.len() > limit - bytes.len() {
                return Err(BodyError::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
    }
    Ok(bytes)
}
