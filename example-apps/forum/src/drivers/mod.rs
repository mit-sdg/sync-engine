mod file;
mod mail;
mod retry;

use std::{fmt, io};

use engine::{
    Reply,
    wire::{Value, object_from},
};
use transport_http::{Driver, DriverContext, Wake};

use crate::generated::App;

pub use file::FileProvider;
pub use mail::{Mail, MailKey, MailProvider, mail, mail_step, mail_with_senders};
pub use retry::Retry;
use retry::{Attempt, Backoff, Page, log_error, stopping};

const MAIL_REQUESTS: &[&str] = &[
    "mail pending",
    "mail next",
    "mail claim",
    "mail sent",
    "mail failed",
];
const TIMING_REQUESTS: &[&str] = &["timing pending", "timing next", "timing due"];

/// Addresses a test harness can deliver with drivers disabled.
pub fn addresses() -> impl Iterator<Item = &'static str> {
    MAIL_REQUESTS.iter().chain(TIMING_REQUESTS).copied()
}

pub fn timing() -> Driver<App> {
    Driver::new(TIMING_REQUESTS.iter().copied(), &["Timing"], |context| {
        let mut retry = Retry::default();
        run(
            &context,
            |context| timer_step(context, &mut retry),
            || false,
        );
    })
}

fn run(
    context: &DriverContext<App>,
    mut step: impl FnMut(&DriverContext<App>) -> io::Result<Option<u64>>,
    ready: impl Fn() -> bool,
) {
    let mut backoff = Backoff::default();
    loop {
        let sequence = context.durable_sequence();
        if context.is_stopping() {
            return;
        }
        let Ok(now) = context.now() else { return };
        let deadline = if let Some(deadline) = backoff.deadline(now) {
            Some(deadline)
        } else {
            match step(context) {
                Ok(deadline) => {
                    backoff = Backoff::default();
                    deadline
                }
                Err(error) if stopping(context, &error) => return,
                Err(error) => {
                    log_error(context, error);
                    let Ok(now) = context.now() else { return };
                    Some(backoff.defer(now))
                }
            }
        };
        if context.wait_past_or(sequence, deadline, || {
            backoff.deadline(now).is_none() && ready()
        }) == Wake::Stopping
        {
            return;
        }
    }
}

/// Delivers one batch of due jobs and returns the next deadline.
pub fn timer_step(context: &DriverContext<App>, retry: &mut Retry) -> io::Result<Option<u64>> {
    let page = Page {
        address: "timing pending",
        rows: "jobs",
        limit: 64,
    };
    retry.process(context, page, 64, |job| {
        match context.request("timing due", object_from([("job", job.clone())]))? {
            Reply::Failed("JobNotDue" | "JobNotFound") => Ok(Attempt::Skipped),
            reply => {
                answer("timing due", reply)?;
                Ok(Attempt::Finished)
            }
        }
    })?;
    let next = next(context, "timing next", "scheduledFor")?;
    Ok(retry.next_deadline(context.now()?, next))
}

fn next(
    context: &DriverContext<App>,
    address: &'static str,
    name: &str,
) -> io::Result<Option<u64>> {
    let reply = answer(address, context.request(address, object_from([]))?)?;
    match field(&reply, name)? {
        Value::Null => Ok(None),
        value => number(value).map(Some),
    }
}

#[derive(Debug)]
struct LoggedFault {
    address: &'static str,
    trace: engine::TraceId,
}

impl fmt::Display for LoggedFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "driver request address={:?} trace={}",
            self.address, self.trace.0
        )
    }
}

impl std::error::Error for LoggedFault {}

fn answer(address: &'static str, reply: Reply<Value, &'static str>) -> io::Result<Value> {
    match reply {
        Reply::Answered(value) => Ok(value),
        Reply::Failed(code) | Reply::CommittedError(code) => Err(io::Error::other(format!(
            "driver request address={address:?} code={code}"
        ))),
        Reply::Faulted(trace) => Err(io::Error::other(LoggedFault { address, trace })),
    }
}

fn invalid_reply() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Unexpected driver reply shape")
}

fn field<'a>(value: &'a Value, name: &str) -> io::Result<&'a Value> {
    value.required_field(name).map_err(|_| invalid_reply())
}

fn list<'a>(value: &'a Value, name: &str) -> io::Result<&'a [Value]> {
    match field(value, name)? {
        Value::List(values) => Ok(values),
        _ => Err(invalid_reply()),
    }
}

fn text(value: &Value) -> io::Result<&str> {
    match value {
        Value::String(text) => Ok(text),
        _ => Err(invalid_reply()),
    }
}

fn number(value: &Value) -> io::Result<u64> {
    match value {
        Value::Integer(number) => u64::try_from(*number).map_err(|_| invalid_reply()),
        _ => Err(invalid_reply()),
    }
}
