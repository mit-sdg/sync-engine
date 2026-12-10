use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

use engine::{Code, Request, Served, wire::Shape};
use hyper::{StatusCode, Uri, header::HeaderName};

use crate::session::{self, InputCookie};

/// The app's HTTP paths, session binding, and error status overrides.
pub struct Contract {
    base: &'static str,
    pub(crate) addresses: Vec<&'static str>,
    pub(crate) session: Option<SessionCookie>,
    statuses: Vec<(Code, u16)>,
}

pub(crate) struct Checked<A: 'static> {
    pub routes: Vec<Route<A>>,
    statuses: BTreeMap<Code, StatusCode>,
}

pub(crate) struct Route<A: 'static> {
    pub path: String,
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
    DuplicateRequest(&'static str),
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
            addresses: Vec::new(),
            session: None,
            statuses: Vec::new(),
        }
    }

    /// Lists the request addresses served over HTTP.
    pub fn expose(mut self, addresses: impl IntoIterator<Item = &'static str>) -> Self {
        self.addresses.extend(addresses);
        self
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
        self.checked::<A>().map(|_| ())
    }

    pub(crate) fn checked<A: Served>(&self) -> Result<Checked<A>, ContractError> {
        let mut issues = Vec::new();
        if !self.base.is_empty() && !valid_path(self.base) {
            issues.push(ContractIssue::BasePath(self.base));
        }
        let requests = A::requests();
        let mut addresses = BTreeSet::new();
        for &address in &self.addresses {
            if !requests.iter().any(|request| request.address == address) {
                issues.push(ContractIssue::UnknownRequest(address));
            } else if !addresses.insert(address) {
                issues.push(ContractIssue::DuplicateRequest(address));
            }
        }
        let mut routes: Vec<_> = requests
            .iter()
            .filter(|request| addresses.contains(request.address))
            .map(|request| Route {
                path: self.path(request.address),
                request,
                session: None,
                cookie: CookieAction::None,
            })
            .collect();
        let mut paths = BTreeSet::new();
        for route in &routes {
            let address = route.request.address;
            let relative = address.strip_prefix('/').unwrap_or(address);
            if relative.is_empty() || !valid_path(&format!("/{relative}")) {
                issues.push(ContractIssue::Address(address));
            } else if matches!(route.path.as_str(), "/health/live" | "/health/ready")
                || !paths.insert(route.path.as_str())
            {
                issues.push(ContractIssue::DuplicatePath(route.path.clone()));
            }
        }
        if let Some(binding) = &self.session {
            binding.check(&mut routes, &mut issues);
        }
        let mut statuses = BTreeMap::new();
        for &(code, status) in &self.statuses {
            if !matches!(code, "BadInput" | "Unauthorized" | "Forbidden" | "NotFound")
                && !routes
                    .iter()
                    .any(|route| route.request.errors.contains(&code))
            {
                issues.push(ContractIssue::UnknownCode(code));
            }
            if !(400..=599).contains(&status) || (code == "InternalError" && status != 500) {
                issues.push(ContractIssue::Status(code, status));
            }
            if statuses
                .insert(
                    code,
                    StatusCode::from_u16(status).unwrap_or(StatusCode::CONFLICT),
                )
                .is_some()
            {
                issues.push(ContractIssue::DuplicateStatus(code));
            }
        }
        if issues.is_empty() {
            Ok(Checked { routes, statuses })
        } else {
            Err(ContractError(issues))
        }
    }

    fn path(&self, address: &str) -> String {
        let base = self.base.strip_suffix('/').unwrap_or(self.base);
        let address = address.strip_prefix('/').unwrap_or(address);
        format!("{base}/{address}")
    }
}

impl<A> Route<A> {
    pub fn takes_request_key(&self) -> bool {
        self.request.takes_request_key() && !matches!(self.cookie, CookieAction::Issue)
    }
}

impl<A> Checked<A> {
    pub fn route(&self, path: &str) -> Option<&Route<A>> {
        let index = self
            .routes
            .binary_search_by_key(&path, |route| route.path.as_str())
            .ok()?;
        self.routes.get(index)
    }

    pub fn error_status(&self, code: &str) -> StatusCode {
        self.statuses.get(code).copied().unwrap_or(match code {
            "BadInput" => StatusCode::BAD_REQUEST,
            "Unauthorized" => StatusCode::UNAUTHORIZED,
            "Forbidden" => StatusCode::FORBIDDEN,
            "InternalError" => StatusCode::INTERNAL_SERVER_ERROR,
            code if code.ends_with("NotFound") => StatusCode::NOT_FOUND,
            _ => StatusCode::CONFLICT,
        })
    }
}

fn valid_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && path
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !b"\"#<>?\\^`{}".contains(&byte))
        && !path.split('/').any(|segment| {
            [".", "..", "%2e", ".%2e", "%2e.", "%2e%2e"]
                .iter()
                .any(|dot| segment.eq_ignore_ascii_case(dot))
        })
        && path.parse::<Uri>().is_ok_and(|uri| uri.path() == path)
}

impl SessionCookie {
    fn check<A>(&self, routes: &mut [Route<A>], issues: &mut Vec<ContractIssue>) {
        if !self
            .name
            .strip_prefix("__Host-")
            .is_some_and(|suffix| HeaderName::from_bytes(suffix.as_bytes()).is_ok())
            || session::clear(self, false).is_none()
        {
            issues.push(ContractIssue::CookieName(self.name));
        }
        let issue = routes
            .iter()
            .map(|route| route.request)
            .find(|request| request.name == self.issue);
        if let Some(issue) = issue {
            if !field(&issue.answer, self.token).is_some_and(session::is_text) {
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
        for route in routes.iter_mut() {
            let request = route.request;
            route.cookie = if request.name == self.issue {
                CookieAction::Issue
            } else if self.clear.contains(&request.name) {
                CookieAction::Clear
            } else {
                CookieAction::None
            };
            if let Some(shape) = field(&request.input, self.input) {
                found = true;
                route.session = InputCookie::from_shape(shape);
                if route.session.is_none() {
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
            if !routes.iter().any(|route| route.request.name == name) {
                issues.push(ContractIssue::UnknownRequest(name));
            }
        }
    }
}

fn field<'a>(shape: &'a Shape, name: &str) -> Option<&'a Shape> {
    if let Shape::Credential(inner) = shape {
        return field(inner, name);
    }
    let Shape::Row(fields) = shape else {
        return None;
    };
    fields
        .iter()
        .find(|(field, _)| *field == name)
        .map(|(_, shape)| shape)
}
#[cfg(test)]
mod tests {
    use super::*;
    use engine::{Fault, Reply, TraceId, application::AfterOutcome};

    struct App;

    impl Served for App {
        fn store_id(&self) -> Option<[u8; 16]> {
            None
        }

        fn has_pending_after(&self) -> bool {
            false
        }

        fn requests() -> &'static [Request<Self>] {
            static ROUTES: std::sync::LazyLock<[Request<App>; 2]> =
                std::sync::LazyLock::new(|| {
                    [
                        Request::read(
                            "publish",
                            "/publish",
                            &[],
                            Shape::Null,
                            Shape::Null,
                            |_, _, _| Reply::Answered(engine::wire::Value::Null),
                        ),
                        Request::read(
                            "draft",
                            "/draft/../publish",
                            &[],
                            Shape::Null,
                            Shape::Null,
                            |_, _, _| Reply::Answered(engine::wire::Value::Null),
                        ),
                    ]
                });
            ROUTES.as_slice()
        }

        fn run_after_with(
            &mut self,
            _: impl FnMut(&mut engine::Store) -> Option<(u64, u64)>,
        ) -> Vec<AfterOutcome> {
            Vec::new()
        }

        fn trace(&self, _: TraceId) -> Option<Fault> {
            None
        }
    }

    #[test]
    fn rejects_a_route_that_a_browser_resolves_to_another_route() {
        assert_eq!(
            Contract::new("/api")
                .expose(["/draft/../publish"])
                .check::<App>()
                .unwrap_err()
                .0,
            [ContractIssue::Address("/draft/../publish")],
        );
    }

    #[test]
    fn rejects_base_paths_that_browsers_rewrite() {
        for base in [
            "/api/./draft",
            "/api/draft/%2E.",
            "/api/a\\b",
            "/api/{draft}",
        ] {
            assert_eq!(
                Contract::new(base)
                    .check::<crate::tests::App>()
                    .unwrap_err()
                    .0,
                [ContractIssue::BasePath(base)],
            );
        }
        assert!(
            Contract::new("/api/.draft/%2Etag")
                .check::<crate::tests::App>()
                .is_ok()
        );
    }
}
