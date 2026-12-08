use std::time::Instant;

use engine::Code;
use http_body_util::Full;
use hyper::{
    Method, Response, StatusCode,
    body::Bytes,
    header::{self, HeaderValue},
};
use serde_json::json;

use crate::log::Log;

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
    code: Option<Code>,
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

    pub fn error(status: StatusCode, code: Code, committed: bool) -> Self {
        let value = if committed {
            json!({"error": code, "committed": true})
        } else {
            json!({"error": code})
        };
        let mut answer = Self::json(status, value.to_string().into_bytes());
        answer.code = Some(code);
        answer
    }

    pub fn fault(trace: Trace, committed: bool) -> Self {
        let mut value = json!({"error": "InternalError", "trace": trace.value()});
        if committed {
            value["committed"] = json!(true);
        }
        let mut answer = Self::json(
            StatusCode::INTERNAL_SERVER_ERROR,
            value.to_string().into_bytes(),
        );
        answer.code = Some("InternalError");
        answer.trace = Some(trace);
        answer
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
        answer.header(header::ACCESS_CONTROL_ALLOW_HEADERS, "Content-Type");
        answer
    }

    pub fn headers(&mut self, origin: Option<&HeaderValue>, credentials: bool) {
        self.header(header::CACHE_CONTROL, "private, no-store");
        self.header(header::VARY, "Origin");
        if let Some(origin) = origin {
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
    code: Option<Code>,
    trace: Option<Trace>,
}

impl<'a> RequestLog<'a> {
    pub fn new(log: &'a Log, method: &'a Method, path: &'a str) -> Self {
        Self {
            log,
            method,
            path,
            start: Instant::now(),
            status: 499,
            code: Some("ClientClosed"),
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
        let trace = match &self.trace {
            Some(trace @ Trace::Transport(_)) => format!("failure={}", trace.value()),
            Some(trace @ Trace::Engine(_)) => format!("trace={}", trace.value()),
            None => "trace=-".into(),
        };
        self.log.write(format_args!(
            "method={} path={:?} status={} code={:?} duration_ms={} {trace}",
            self.method,
            self.path,
            self.status,
            self.code.unwrap_or("-"),
            self.start.elapsed().as_millis(),
        ));
    }
}
