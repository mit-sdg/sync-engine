use std::{collections::BTreeMap, error::Error, fmt};

use engine::{Code, Request, Served, wire::Shape};
use hyper::{StatusCode, Uri, header::HeaderName};

use crate::session::{self, InputCookie, Token};

/// The app's HTTP paths, session binding, and error status overrides.
pub struct Contract {
    base: &'static str,
    pub(crate) session: Option<SessionCookie>,
    statuses: Vec<(Code, u16)>,
}

pub(crate) struct Route<A: 'static> {
    pub request: &'static Request<A>,
    pub session: Option<InputCookie>,
    pub cookie: CookieAction,
}

#[derive(Clone, Copy)]
pub(crate) enum CookieAction {
    None,
    Issue,
    Clear,
}

/// The request and wire fields that manage a session cookie.
pub struct SessionCookie {
    pub name: &'static str,
    pub input: &'static str,
    pub issue: &'static str,
    pub token: &'static str,
    pub expiry: &'static str,
    pub clear: &'static [&'static str],
}

#[derive(Debug, PartialEq, Eq)]
pub enum ContractIssue {
    BasePath(&'static str),
    Address(&'static str),
    DuplicatePath(String),
    CookieName(&'static str),
    MissingInput(&'static str),
    InputShape(&'static str, &'static str),
    UnknownRequest(&'static str),
    TokenField(&'static str),
    ExpiryField(&'static str),
    IssueClears(&'static str),
    UnknownCode(Code),
    Status(Code, u16),
    DuplicateStatus(Code),
}

/// All mismatches found when checking an HTTP contract.
#[derive(Debug, PartialEq, Eq)]
pub struct ContractError(pub Vec<ContractIssue>);

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Invalid HTTP contract: {:?}", self.0)
    }
}

impl Error for ContractError {}

impl Contract {
    pub fn new(base: &'static str) -> Self {
        Self {
            base,
            session: None,
            statuses: Vec::new(),
        }
    }

    pub fn session(mut self, binding: SessionCookie) -> Self {
        self.session = Some(binding);
        self
    }

    /// Overrides the status of an application error.
    pub fn status(mut self, code: Code, status: u16) -> Self {
        self.statuses.push((code, status));
        self
    }

    pub fn check<A: Served>(&self) -> Result<(), ContractError> {
        self.routes::<A>().map(|_| ())
    }

    pub(crate) fn routes<A: Served>(&self) -> Result<BTreeMap<String, Route<A>>, ContractError> {
        let mut issues = Vec::new();
        if !self.base.is_empty() && !valid_path(self.base) {
            issues.push(ContractIssue::BasePath(self.base));
        }
        let requests = A::requests();
        let mut routes = BTreeMap::new();
        for request in requests {
            let address = request.address.strip_prefix('/').unwrap_or(request.address);
            let path = self.path(request.address);
            if address.is_empty() || address.starts_with('/') || !valid_path(&format!("/{address}"))
            {
                issues.push(ContractIssue::Address(request.address));
                continue;
            }
            let (session, cookie) =
                self.session
                    .as_ref()
                    .map_or((None, CookieAction::None), |binding| {
                        let cookie = if binding.issue == request.name {
                            CookieAction::Issue
                        } else if binding.clear.contains(&request.name) {
                            CookieAction::Clear
                        } else {
                            CookieAction::None
                        };
                        (
                            field(&request.input, binding.input).and_then(InputCookie::from_shape),
                            cookie,
                        )
                    });
            if matches!(path.as_str(), "/health/live" | "/health/ready")
                || routes
                    .insert(
                        path.clone(),
                        Route {
                            request,
                            session,
                            cookie,
                        },
                    )
                    .is_some()
            {
                issues.push(ContractIssue::DuplicatePath(path));
            }
        }
        if let Some(binding) = &self.session {
            binding.check(requests, &mut issues);
        }
        let mut statuses = BTreeMap::new();
        for &(code, status) in &self.statuses {
            if !matches!(code, "BadInput" | "Unauthorized" | "Forbidden" | "NotFound")
                && !requests
                    .iter()
                    .any(|request| request.errors.contains(&code))
            {
                issues.push(ContractIssue::UnknownCode(code));
            }
            if !(400..=599).contains(&status) {
                issues.push(ContractIssue::Status(code, status));
            }
            if statuses.insert(code, status).is_some() {
                issues.push(ContractIssue::DuplicateStatus(code));
            }
        }
        if issues.is_empty() {
            Ok(routes)
        } else {
            Err(ContractError(issues))
        }
    }

    pub(crate) fn path(&self, address: &str) -> String {
        let base = self.base.strip_suffix('/').unwrap_or(self.base);
        let address = address.strip_prefix('/').unwrap_or(address);
        format!("{base}/{address}")
    }

    pub(crate) fn error_status(&self, code: Code) -> StatusCode {
        self.statuses
            .iter()
            .find(|(name, _)| *name == code)
            .and_then(|(_, status)| StatusCode::from_u16(*status).ok())
            .unwrap_or(match code {
                "BadInput" => StatusCode::BAD_REQUEST,
                "Unauthorized" => StatusCode::UNAUTHORIZED,
                "Forbidden" => StatusCode::FORBIDDEN,
                code if code.ends_with("NotFound") => StatusCode::NOT_FOUND,
                _ => StatusCode::CONFLICT,
            })
    }
}

fn valid_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains('#')
        && path.parse::<Uri>().is_ok_and(|uri| uri.path() == path)
}

impl SessionCookie {
    fn check<A>(&self, requests: &[Request<A>], issues: &mut Vec<ContractIssue>) {
        if !self
            .name
            .strip_prefix("__Host-")
            .is_some_and(|suffix| HeaderName::from_bytes(suffix.as_bytes()).is_ok())
            || session::clear(self, false).is_none()
        {
            issues.push(ContractIssue::CookieName(self.name));
        }
        let issue = requests.iter().find(|request| request.name == self.issue);
        let token =
            issue.and_then(|request| Token::from_shape(field(&request.answer, self.token)?));
        if let Some(issue) = issue {
            if token.is_none() {
                issues.push(ContractIssue::TokenField(self.token));
            }
            if !matches!(
                field(&issue.answer, self.expiry),
                Some(Shape::Time | Shape::Integer)
            ) || self.expiry == self.token
            {
                issues.push(ContractIssue::ExpiryField(self.expiry));
            }
        } else {
            issues.push(ContractIssue::UnknownRequest(self.issue));
        }
        let mut found = false;
        for request in requests {
            if let Some(shape) = field(&request.input, self.input) {
                found = true;
                if Token::from_shape(required_shape(shape))
                    .is_none_or(|kind| token.is_some_and(|token| token != kind))
                {
                    issues.push(ContractIssue::InputShape(request.name, self.input));
                }
            }
        }
        if !found {
            issues.push(ContractIssue::MissingInput(self.input));
        }
        for &name in self.clear {
            if name == self.issue && issue.is_some() {
                issues.push(ContractIssue::IssueClears(name));
            }
            if !requests.iter().any(|request| request.name == name) {
                issues.push(ContractIssue::UnknownRequest(name));
            }
        }
    }
}

pub(crate) fn field<'a>(shape: &'a Shape, name: &str) -> Option<&'a Shape> {
    let Shape::Row(fields) = shape else {
        return None;
    };
    fields
        .iter()
        .find(|(field, _)| *field == name)
        .map(|(_, shape)| shape)
}
pub(crate) fn required_shape(mut shape: &Shape) -> &Shape {
    while let Shape::Optional(inner) | Shape::Nullable(inner) = shape {
        shape = inner;
    }
    shape
}
