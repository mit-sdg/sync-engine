use std::{
    collections::BTreeSet,
    fmt, io,
    num::NonZeroUsize,
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

use engine::{
    Reply,
    wire::{Value, object_from},
};
use transport_http::{Driver, DriverContext};

use crate::generated::App;

use super::{
    MAIL_REQUESTS, Retry, answer, field, invalid_reply, next, number,
    retry::{Attempt, Backoff, Page},
    run, text,
};

const PAGE: Page = Page {
    address: "mail pending",
    rows: "messages",
    limit: 8,
};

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
/// deadline occupies one sender until the call returns.
pub trait MailProvider: Send + Sync {
    fn send(&self, key: &MailKey, mail: Mail<'_>, deadline: Instant) -> io::Result<()>;
}

/// Builds a mail driver with eight senders.
pub fn mail(provider: impl MailProvider + 'static) -> Driver<App> {
    mail_with_senders(provider, NonZeroUsize::new(8).unwrap_or(NonZeroUsize::MIN))
}

/// Builds a mail driver with the given number of senders.
pub fn mail_with_senders(
    provider: impl MailProvider + 'static,
    senders: NonZeroUsize,
) -> Driver<App> {
    Driver::new(
        MAIL_REQUESTS.iter().copied(),
        &["Mailing"],
        move |context| {
            let senders = senders.get();
            let capacity = senders.saturating_add(PAGE.limit);
            let (dispatch, work) = mpsc::channel();
            let work = Mutex::new(work);
            let finished = Mutex::new(Vec::new());
            context.with_workers(|scope| {
                for _ in 0..senders {
                    if context
                        .spawn_worker(scope, || worker(&context, &provider, &work, &finished))
                        .is_err()
                    {
                        drop(dispatch);
                        return;
                    }
                }
                let mut pending = Pending::default();
                run(
                    &context,
                    |context| pending.step(context, capacity, &dispatch, &finished),
                    || finished.lock().is_ok_and(|finished| !finished.is_empty()),
                );
                drop(dispatch);
            });
        },
    )
}

type Completion = (Value, io::Result<Attempt>);

fn worker(
    context: &DriverContext<App>,
    provider: &impl MailProvider,
    work: &Mutex<mpsc::Receiver<Value>>,
    finished: &Mutex<Vec<Completion>>,
) {
    while let Some(message) = work.lock().ok().and_then(|work| work.recv().ok()) {
        if context.is_stopping() {
            return;
        }
        let result = deliver(context, provider, &message);
        {
            let mut finished = finished
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            finished.push((message, result));
        }
        context.notify();
    }
}

#[derive(Default)]
struct Pending {
    in_flight: BTreeSet<String>,
    retry: Retry,
    overdue: Backoff,
}

impl Pending {
    fn step(
        &mut self,
        context: &DriverContext<App>,
        capacity: usize,
        dispatch: &mpsc::Sender<Value>,
        finished: &Mutex<Vec<Completion>>,
    ) -> io::Result<Option<u64>> {
        let completed = std::mem::take(
            &mut *finished
                .lock()
                .map_err(|error| io::Error::other(error.to_string()))?,
        );
        for (message, result) in completed {
            let key = text(&message)?;
            self.in_flight.remove(key);
            self.retry.finish(context, key, result)?;
        }

        let free = capacity - self.in_flight.len();
        if free == 0 {
            return Ok(None);
        }
        self.retry.process(context, PAGE, free, |message| {
            let key = text(message)?;
            if self.in_flight.contains(key) {
                return Ok(Attempt::InFlight);
            }
            dispatch.send(message.clone()).map_err(io::Error::other)?;
            self.in_flight.insert(key.into());
            Ok(Attempt::Dispatched)
        })?;
        if self.in_flight.len() == capacity {
            return Ok(None);
        }

        let next = next(context, "mail next", "retryAt")?;
        let now = context.now()?;
        let deadline = self.retry.next_deadline(now, next);
        if !self.in_flight.is_empty() && deadline.is_some_and(|at| at <= now) {
            // An in-flight row can mask later retry times after its lease expires.
            return Ok(Some(
                self.overdue
                    .deadline(now)
                    .unwrap_or_else(|| self.overdue.defer(now)),
            ));
        }
        self.overdue = Backoff::default();
        Ok(deadline)
    }
}

/// Delivers at most one attempt when stepping the driver with an injected clock.
pub fn mail_step(
    context: &DriverContext<App>,
    retry: &mut Retry,
    provider: &impl MailProvider,
) -> io::Result<Option<u64>> {
    retry.process(context, PAGE, 1, |message| {
        deliver(context, provider, message)
    })?;
    let next = next(context, "mail next", "retryAt")?;
    Ok(retry.next_deadline(context.now()?, next))
}

fn deliver(
    context: &DriverContext<App>,
    provider: &impl MailProvider,
    message: &Value,
) -> io::Result<Attempt> {
    match context.request("mail claim", object_from([("message", message.clone())]))? {
        Reply::Failed("NotClaimable" | "MessageNotFound") => Ok(Attempt::Skipped),
        reply => {
            let attempt = answer("mail claim", reply)?;
            send(context, provider, message, &attempt)?;
            Ok(Attempt::Finished)
        }
    }
}

fn send(
    context: &DriverContext<App>,
    provider: &impl MailProvider,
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
