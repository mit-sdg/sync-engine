use http_body_util::Full;
use hyper::{
    Method, Response, StatusCode,
    body::Bytes,
    header::{self, HeaderValue},
};
use serde_json::json;
use std::{borrow::Cow, time::Instant};

use crate::log::Log;

const REPLAYED: &str = "Idempotent-Replayed";

pub(crate) type Body = Full<Bytes>;

pub(crate) enum Trace {
    Engine(engine::TraceId),
    Transport(u64),
}

impl Trace {
    fn value(&self) -> String {
        match self {
            Self::Engine(id) => id.0.to_string(),
            Self::Transport(id) => format!("http-{id}"),
        }
    }
}

pub(crate) struct Answer {
    response: Response<Body>,
    code: Option<Cow<'static, str>>,
    trace: Option<Trace>,
}

impl Answer {
    fn new(status: StatusCode, bytes: impl Into<Bytes>) -> Self {
        let mut response = Response::new(Full::new(bytes.into()));
        *response.status_mut() = status;
        Self {
            response,
            code: None,
            trace: None,
        }
    }

    pub fn json(status: StatusCode, bytes: impl Into<Bytes>) -> Self {
        let mut answer = Self::new(status, bytes);
        answer.header(header::CONTENT_TYPE, "application/json");
        answer
    }

    pub fn header(&mut self, name: header::HeaderName, value: &'static str) {
        self.response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }

    pub fn error(status: StatusCode, code: impl Into<Cow<'static, str>>, committed: bool) -> Self {
        Self::error_envelope(status, code.into(), committed, None)
    }

    pub fn fault(trace: Trace, committed: bool) -> Self {
        Self::error_envelope(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InternalError".into(),
            committed,
            Some(trace),
        )
    }

    fn error_envelope(
        status: StatusCode,
        code: Cow<'static, str>,
        committed: bool,
        trace: Option<Trace>,
    ) -> Self {
        let mut value = json!({"error": code});
        if let Some(trace) = &trace {
            value["trace"] = json!(trace.value());
        }
        if committed {
            value["committed"] = json!(true);
        }
        let mut answer = Self::json(status, value.to_string().into_bytes());
        if status == StatusCode::SERVICE_UNAVAILABLE {
            answer.header(header::RETRY_AFTER, "1");
        }
        answer.code = Some(code);
        answer.trace = trace;
        answer
    }

    pub fn replayed(mut self) -> Self {
        self.header(
            header::HeaderName::from_static("idempotent-replayed"),
            "true",
        );
        self
    }

    pub fn close(mut self) -> Self {
        self.header(header::CONNECTION, "close");
        self
    }

    pub fn cookie(mut self, cookie: Option<HeaderValue>) -> Self {
        if let Some(cookie) = cookie {
            self.response
                .headers_mut()
                .insert(header::SET_COOKIE, cookie);
        }
        self
    }

    pub fn preflight() -> Self {
        let mut answer = Self::new(StatusCode::NO_CONTENT, Bytes::new());
        answer.header(header::ACCESS_CONTROL_ALLOW_METHODS, "POST");
        answer.header(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            "Content-Type, Idempotency-Key",
        );
        answer
    }

    pub fn headers(&mut self, origin: Option<&HeaderValue>, credentials: bool) {
        self.header(header::CACHE_CONTROL, "private, no-store");
        self.header(header::VARY, "Origin");
        if let Some(origin) = origin {
            self.header(header::ACCESS_CONTROL_EXPOSE_HEADERS, REPLAYED);
            self.response
                .headers_mut()
                .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.clone());
            if credentials {
                self.header(header::ACCESS_CONTROL_ALLOW_CREDENTIALS, "true");
            }
        }
    }
}

pub(crate) struct RequestLog<'a> {
    log: &'a Log,
    method: &'a Method,
    path: &'a str,
    start: Instant,
    status: u16,
    code: Option<Cow<'static, str>>,
    trace: Option<Trace>,
}

impl<'a> RequestLog<'a> {
    pub fn new(log: &'a Log, method: &'a Method, path: &'a str) -> Self {
        Self {
            log,
            method,
            path: &path[..path.floor_char_boundary(256)],
            start: Instant::now(),
            status: 499,
            code: Some("ClientClosed".into()),
            trace: None,
        }
    }
    pub fn finish(mut self, answer: Answer) -> Response<Body> {
        self.status = answer.response.status().as_u16();
        self.code = answer.code;
        self.trace = answer.trace;
        answer.response
    }
}

impl Drop for RequestLog<'_> {
    fn drop(&mut self) {
        let trace = self.trace.as_ref().map_or_else(|| "-".into(), Trace::value);
        self.log.write(format_args!(
            "method={} path={:?} status={} code={:?} duration_ms={} trace={trace}",
            self.method,
            self.path,
            self.status,
            self.code.as_deref().unwrap_or("-"),
            self.start.elapsed().as_millis(),
        ));
    }
}
