use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use engine::{Code, Reply, Request, Served, wire::Value};
use http_body_util::BodyExt;
use hyper::{
    HeaderMap, Method, Request as HttpRequest, Response, StatusCode,
    body::Incoming,
    header::{self, HeaderValue},
};
use tokio::sync::oneshot;
use tokio::time;

use crate::{
    Contract, RunError, WriterHandle,
    contract::field,
    json,
    response::{Answer, Body, RequestLog},
    session,
    writer::{Finished, HttpWork, Work},
};

pub(crate) struct Http<A: 'static> {
    pub contract: Contract,
    pub routes: BTreeMap<String, &'static Request<A>>,
    pub origins: Vec<HeaderValue>,
    pub credentials: bool,
    pub body_limit: usize,
    pub body_timeout: Duration,
    pub queue_timeout: Duration,
    pub writer: WriterHandle<A>,
    pub trace: AtomicU64,
}

impl<A: Served> Http<A> {
    pub async fn handle(
        &self,
        request: HttpRequest<Incoming>,
    ) -> Result<Response<Body>, std::convert::Infallible> {
        let (parts, body) = request.into_parts();
        let method = &parts.method;
        let path = parts.uri.path();
        let log = RequestLog::new(method, path);
        let mut origins = parts.headers.get_all(header::ORIGIN).iter();
        let origin = origins.next();
        let allowed =
            origins.next().is_none() && origin.is_none_or(|origin| self.origins.contains(origin));
        let mut answer = if allowed {
            self.route(method, path, &parts.headers, origin.is_some(), body)
                .await
        } else {
            Answer::error(StatusCode::FORBIDDEN, "Forbidden", false)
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
    ) -> Answer {
        if method == Method::GET {
            match path {
                "/health/live" => return Answer::json(StatusCode::OK, b"{}".as_slice()),
                "/health/ready" => {
                    return match self.writer.available() {
                        Ok(_) => Answer::json(StatusCode::OK, b"{}".as_slice()),
                        Err(_) => {
                            Answer::error(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", false)
                        }
                    };
                }
                _ => {}
            }
        }
        let Some(&request) = self.routes.get(path) else {
            return Answer::error(StatusCode::NOT_FOUND, "NotFound", false);
        };
        if method == Method::OPTIONS
            && has_origin
            && one_header(headers, header::ACCESS_CONTROL_REQUEST_METHOD)
                .is_some_and(|method| method == "POST")
        {
            return Answer::preflight();
        }
        if method != Method::POST {
            let mut answer =
                Answer::error(StatusCode::METHOD_NOT_ALLOWED, "MethodNotAllowed", false);
            answer.header(header::ALLOW, "POST");
            return answer;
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
            return Answer::error(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "UnsupportedMediaType",
                false,
            );
        }
        if let Err(error) = self.writer.available() {
            return self.unavailable(error);
        }
        let bytes = match tokio::time::timeout(self.body_timeout, read_body(body, self.body_limit))
            .await
        {
            Ok(Ok(bytes)) => bytes,
            Ok(Err(BodyError::TooLarge)) => {
                return Answer::error(StatusCode::PAYLOAD_TOO_LARGE, "PayloadTooLarge", false);
            }
            Ok(Err(BodyError::Read)) => return self.error("BadInput", false),
            Err(_) => return Answer::error(StatusCode::REQUEST_TIMEOUT, "RequestTimeout", false),
        };
        let Some(mut input) = json::decode(&bytes) else {
            return self.error("BadInput", false);
        };
        if let Some(binding) = &self.contract.session
            && let Some(shape) = field(&request.input, binding.input)
            && let Err(code) = session::inject(binding, shape, headers, &mut input)
        {
            return self.error(code, false);
        }
        let finished = match self.dispatch(request, input).await {
            Ok(finished) => finished,
            Err(error) => return self.unavailable(error),
        };
        self.render(request, finished)
    }

    fn unavailable(&self, error: RunError) -> Answer {
        if error == RunError::Stopped {
            self.fault(None)
        } else {
            Answer::error(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", false)
        }
    }

    async fn dispatch(
        &self,
        request: &'static Request<A>,
        input: Value,
    ) -> Result<Finished, RunError> {
        let (reply, mut receive) = oneshot::channel();
        let claimed = Arc::new(AtomicBool::new(false));
        let deadline = time::Instant::now().checked_add(self.queue_timeout);
        self.writer.submit(Work::Http(HttpWork {
            request,
            input,
            reply,
            deadline,
            claimed: Arc::clone(&claimed),
        }))?;
        let result = if let Some(deadline) = deadline {
            match time::timeout_at(deadline, &mut receive).await {
                Ok(result) => result,
                Err(_) if claimed.swap(true, Ordering::AcqRel) => receive.await,
                Err(_) => return Err(RunError::Unavailable),
            }
        } else {
            receive.await
        };
        result
            .map_err(|_| RunError::Stopped)?
            .ok_or(RunError::Unavailable)
    }

    fn render(&self, request: &Request<A>, finished: Finished) -> Answer {
        let mut cookie = None;
        let binding = self.contract.session.as_ref();
        let mut answer = match finished.reply {
            Reply::Answered(mut value) => {
                let result = (|| {
                    if let Some(binding) = binding.filter(|binding| binding.issue == request.name) {
                        if !value.has_only_safe_integers() {
                            return None;
                        }
                        cookie = Some(session::issue(
                            binding,
                            &mut value,
                            finished.now,
                            self.credentials,
                        )?);
                    }
                    json::encode(&value)
                })();
                let Some(bytes) = result else {
                    return self.fault(Some((finished.now, finished.seed)));
                };
                Answer::json(StatusCode::OK, bytes)
            }
            Reply::Failed(code) => self.error(code, false),
            Reply::CommittedError(code) => self.error(code, true),
            Reply::Faulted(trace) => {
                Answer::fault(trace.0.to_string(), Some((finished.now, finished.seed)))
            }
        };
        if let Some(binding) = binding.filter(|binding| binding.clear.contains(&request.name)) {
            cookie = session::clear(binding, self.credentials);
        }
        if let Some(cookie) = cookie {
            answer
                .response
                .headers_mut()
                .insert(header::SET_COOKIE, cookie);
        }
        answer
    }

    fn error(&self, code: Code, committed: bool) -> Answer {
        let mut answer = Answer::error(self.contract.error_status(code), code, committed);
        if code == "Unauthorized"
            && let Some(binding) = &self.contract.session
            && let Some(cookie) = session::clear(binding, self.credentials)
        {
            answer
                .response
                .headers_mut()
                .insert(header::SET_COOKIE, cookie);
        }
        answer
    }

    fn fault(&self, inputs: Option<(u64, u64)>) -> Answer {
        let id = self.trace.fetch_add(1, Ordering::Relaxed);
        Answer::fault(format!("http-{id}"), inputs)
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
    use hyper::body::Body as _;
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
