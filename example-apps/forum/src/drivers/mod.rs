mod file;
mod retry;

use std::{
    fmt, io,
    time::{Duration, Instant},
};

use engine::{
    Reply,
    wire::{Value, object_from},
};
use transport_http::{Driver, DriverContext, Wake};

use crate::generated::App;

pub use file::FileProvider;
pub use retry::Retry;
use retry::{Backoff, Page, log_error, stopping};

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

/// A key identifying one delivery across retries.
pub struct MailKey {
    store: [u8; 16],
    message: u64,
    generation: u64,
}

impl fmt::Display for MailKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.store {
            write!(f, "{byte:02x}")?;
        }
        write!(f, "-Mailing.Messages~{}-{}", self.message, self.generation)
    }
}

/// The rendered email authorized by a claim.
pub struct Mail<'a> {
    pub recipient: &'a str,
    pub subject: &'a str,
    pub text: &'a str,
    pub html: &'a str,
}

/// A synchronous mail provider for the forum driver.
///
/// Enforce the supplied deadline with I/O timeouts, including network timeouts.
/// The driver cannot interrupt a blocking call. A provider stuck past its
/// deadline stops delivery until the call returns. The file provider is a
/// stand-in for tests and demos.
pub trait MailProvider {
    fn send(&mut self, key: &MailKey, mail: Mail<'_>, deadline: Instant) -> io::Result<()>;
}

pub fn mail(mut provider: impl MailProvider + Send + 'static) -> Driver<App> {
    Driver::new(
        MAIL_REQUESTS.iter().copied(),
        &["Mailing"],
        move |context| {
            let mut retry = Retry::default();
            run(&context, |context| {
                mail_step(context, &mut retry, &mut provider)
            });
        },
    )
}

pub fn timing() -> Driver<App> {
    Driver::new(TIMING_REQUESTS.iter().copied(), &["Timing"], |context| {
        let mut retry = Retry::default();
        run(&context, |context| timer_step(context, &mut retry));
    })
}

fn run(
    context: &DriverContext<App>,
    mut step: impl FnMut(&DriverContext<App>) -> io::Result<Option<u64>>,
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
        if context.wait_past(sequence, deadline) == Wake::Stopping {
            return;
        }
    }
}

/// Delivers at most one mail attempt and returns the next deadline.
pub fn mail_step(
    context: &DriverContext<App>,
    retry: &mut Retry,
    provider: &mut impl MailProvider,
) -> io::Result<Option<u64>> {
    let page = Page {
        address: "mail pending",
        rows: "messages",
        limit: 8,
    };
    retry.process(context, page, 1, |message| {
        match context.request("mail claim", object_from([("message", message.clone())]))? {
            Reply::Failed("NotClaimable" | "MessageNotFound") => Ok(false),
            reply => {
                let attempt = answer("mail claim", reply)?;
                send(context, provider, message, &attempt)?;
                Ok(true)
            }
        }
    })?;
    let next = next(context, "mail next", "retryAt")?;
    Ok(retry.next_deadline(context.now()?, next))
}

fn send(
    context: &DriverContext<App>,
    provider: &mut impl MailProvider,
    message: &Value,
    attempt: &Value,
) -> io::Result<()> {
    let generation = field(attempt, "generation")?;
    let key = MailKey {
        store: context.store_id(),
        message: text(message)?
            .strip_prefix("Mailing.Messages~")
            .and_then(|number| number.parse().ok())
            .ok_or_else(invalid_reply)?,
        generation: number(generation)?,
    };
    let mail = Mail {
        recipient: text(field(attempt, "recipient")?)?,
        subject: text(field(attempt, "subject")?)?,
        text: text(field(attempt, "text")?)?,
        html: text(field(attempt, "html")?)?,
    };
    let mut fields = vec![
        ("message", message.clone()),
        ("generation", generation.clone()),
    ];
    let outcome = provider.send(&key, mail, Instant::now() + Duration::from_secs(10));
    let address = match outcome {
        Ok(()) => "mail sent",
        Err(error) => {
            fields.push(("attempts", field(attempt, "attempts")?.clone()));
            fields.push(("reason", Value::String(error.to_string())));
            "mail failed"
        }
    };
    answer(address, context.report(address, object_from(fields))?)?;
    Ok(())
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
            Reply::Failed("JobNotDue" | "JobNotFound") => Ok(false),
            reply => {
                answer("timing due", reply)?;
                Ok(true)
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
