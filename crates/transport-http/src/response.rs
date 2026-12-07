use std::time::Instant;

use engine::Code;
use http_body_util::Full;
use hyper::{
    Method, Response, StatusCode,
    body::Bytes,
    header::{self, HeaderValue},
};
use serde_json::json;

use crate::writer;

pub(crate) type Body = Full<Bytes>;

pub(crate) struct Answer {
    pub response: Response<Body>,
    code: Option<Code>,
    trace: Option<String>,
    inputs: Option<(u64, u64)>,
}

impl Answer {
    fn new(status: StatusCode, bytes: impl Into<Bytes>) -> Self {
        let mut response = Response::new(Full::new(bytes.into()));
        *response.status_mut() = status;
        Self {
            response,
            code: None,
            trace: None,
            inputs: None,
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

    pub fn fault(trace: String, inputs: Option<(u64, u64)>) -> Self {
        let value = json!({"error": "InternalError", "trace": trace});
        let mut answer = Self::json(
            StatusCode::INTERNAL_SERVER_ERROR,
            value.to_string().into_bytes(),
        );
        answer.code = Some("InternalError");
        answer.trace = Some(trace);
        answer.inputs = inputs;
        answer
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
        if matches!(
            self.response.status(),
            StatusCode::PAYLOAD_TOO_LARGE | StatusCode::REQUEST_TIMEOUT
        ) {
            self.header(header::CONNECTION, "close");
        }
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
    method: &'a Method,
    path: &'a str,
    start: Instant,
    status: u16,
    code: Option<Code>,
    trace: Option<String>,
    inputs: Option<(u64, u64)>,
}

impl<'a> RequestLog<'a> {
    pub fn new(method: &'a Method, path: &'a str) -> Self {
        Self {
            method,
            path,
            start: Instant::now(),
            status: 499,
            code: Some("ClientClosed"),
            trace: None,
            inputs: None,
        }
    }
    pub fn finish(mut self, answer: Answer) -> Response<Body> {
        self.status = answer.response.status().as_u16();
        self.code = answer.code;
        self.trace = answer.trace;
        self.inputs = answer.inputs;
        answer.response
    }
}

impl Drop for RequestLog<'_> {
    fn drop(&mut self) {
        let replay = self
            .inputs
            .map_or_else(String::new, |(now, seed)| format!(" now={now} seed={seed}"));
        writer::log(format_args!(
            "method={} path={:?} status={} code={:?} duration_ms={} trace={}{replay}",
            self.method,
            self.path,
            self.status,
            self.code.unwrap_or("-"),
            self.start.elapsed().as_millis(),
            self.trace.as_deref().unwrap_or("-"),
        ));
    }
}
