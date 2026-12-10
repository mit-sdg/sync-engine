//! Serve an engine app's request registry over HTTP/1.1.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod client;
mod contract;
mod drivers;
mod http;
mod log;
mod response;
mod server;
mod session;
mod write_deadline;
mod writer;

#[cfg(test)]
mod tests;

use std::{
    error::Error,
    fmt, io,
    net::SocketAddr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub use client::client_ts;
pub use contract::{Contract, ContractError, ContractIssue, SessionCookie};
pub use drivers::{Driver, DriverContext, ExposureIssue, Wake};
pub use log::{install_panic_hook, report_fatal};
pub use server::serve;
pub use writer::{RunError, WriterHandle};

/// Deployment settings for one server.
pub struct Settings<A: 'static> {
    pub bind: SocketAddr,
    pub drivers: Vec<Driver<A>>,
    pub driver_shutdown_timeout: Duration,
    pub test_only: Vec<&'static str>,
    pub public_origin: String,
    pub allowed_origins: Vec<String>,
    pub cross_origin_credentials: bool,
    pub connection_limit: usize,
    pub body_limit: usize,
    pub json_value_limit: usize,
    pub reader_threads: usize,
    pub queue_size: usize,
    pub commit_batch_writes: u64,
    /// Age of the oldest unsynced write that triggers a sync between flows.
    pub commit_batch_age: Duration,
    pub request_key_retention: Duration,
    pub queue_timeout: Duration,
    pub header_timeout: Duration,
    pub body_timeout: Duration,
    pub response_timeout: Duration,
    pub clock: Box<dyn FnMut() -> u64 + Send>,
    pub seed: Box<dyn FnMut() -> Result<u64, io::Error> + Send>,
    /// Receives the bound address and writer handle when the listener opens.
    pub on_listening: Box<dyn FnOnce(SocketAddr, WriterHandle<A>) + Send>,
}

impl<A> Default for Settings<A> {
    fn default() -> Self {
        Self {
            bind: ([127, 0, 0, 1], 8080).into(),
            drivers: Vec::new(),
            driver_shutdown_timeout: Duration::from_secs(10),
            test_only: Vec::new(),
            public_origin: "http://localhost:8080".into(),
            allowed_origins: Vec::new(),
            cross_origin_credentials: false,
            connection_limit: 128,
            body_limit: 1024 * 1024,
            json_value_limit: 16_384,
            reader_threads: std::thread::available_parallelism()
                .map_or(1, |cores| cores.get().saturating_sub(1).max(1)),
            queue_size: 64,
            commit_batch_writes: 64,
            commit_batch_age: Duration::from_millis(10),
            request_key_retention: Duration::from_secs(24 * 60 * 60),
            queue_timeout: Duration::from_secs(30),
            header_timeout: Duration::from_secs(5),
            body_timeout: Duration::from_secs(10),
            response_timeout: Duration::from_secs(30),
            clock: Box::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |elapsed| {
                        u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
                    })
            }),
            seed: Box::new(|| getrandom::u64().map_err(io::Error::other)),
            on_listening: Box::new(|_, _| {}),
        }
    }
}

/// A server setup or runtime failure.
#[derive(Debug)]
pub enum ServeError {
    Contract(ContractError),
    Exposure(Vec<ExposureIssue>),
    Driver(io::Error),
    Settings(&'static str),
    Origin {
        canonical: String,
    },
    Io(io::Error),
    Startup(String),
    WriterStopped,
    AfterBlocked {
        reaction: &'static str,
        run: u64,
        fault: Box<engine::Fault>,
    },
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Contract(error) => error.fmt(f),
            Self::Exposure(issues) => write!(f, "Invalid request exposure: {issues:?}"),
            Self::Driver(error) => write!(f, "Driver stopped: {error}"),
            Self::Settings(message) => f.write_str(message),
            Self::Origin { canonical } => write!(f, "Configured origin must be {canonical}"),
            Self::Io(error) => error.fmt(f),
            Self::Startup(fault) => write!(f, "Application startup failed: {fault}"),
            Self::WriterStopped => f.write_str("Application writer stopped"),
            Self::AfterBlocked {
                reaction,
                run,
                fault,
            } => write!(
                f,
                "After run #{run} ({reaction:?}) could not leave the queue: {fault}"
            ),
        }
    }
}

impl Error for ServeError {}

impl From<io::Error> for ServeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
