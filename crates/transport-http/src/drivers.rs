use std::{io, thread};

use engine::{Code, Reply, Served, wire::Value};

use crate::{RunError, WriterHandle, log::Log};

/// Why a wait on the durable sequence ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wake {
    Advanced(u64),
    Deadline,
    Notified,
    Stopping,
}

/// A mismatch between the request registry and the transport configuration.
#[derive(Debug, PartialEq, Eq)]
pub enum ExposureIssue {
    UnknownRequest(&'static str),
    MultipleTransports(&'static str),
    Unserved(&'static str),
    TestOnlyServed(&'static str),
}

type Run<A> = Box<dyn FnOnce(DriverContext<A>) + Send>;

/// The request addresses and run loop of one driver.
pub struct Driver<A: 'static> {
    addresses: Vec<&'static str>,
    pub(crate) watches: &'static [&'static str],
    run: Run<A>,
}

impl<A: Served> Driver<A> {
    pub fn new(
        addresses: impl IntoIterator<Item = &'static str>,
        watches: &'static [&'static str],
        run: impl FnOnce(DriverContext<A>) + Send + 'static,
    ) -> Self {
        Self {
            addresses: addresses.into_iter().collect(),
            watches,
            run: Box::new(run),
        }
    }

    pub(crate) fn spawn(
        self,
        writer: WriterHandle<A>,
        watcher: usize,
        log: Log,
        failed: tokio::sync::mpsc::UnboundedSender<io::Error>,
    ) -> io::Result<thread::JoinHandle<io::Result<()>>> {
        thread::Builder::new()
            .name("app-driver".into())
            .spawn(move || {
                if let Some(store_id) = writer.driver_store() {
                    let context = DriverContext {
                        writer,
                        watcher,
                        log,
                        addresses: self.addresses,
                        store_id,
                        failed: failed.clone(),
                    };
                    run(&failed, || (self.run)(context))
                } else {
                    Ok(())
                }
            })
    }
}

fn run(
    failed: &tokio::sync::mpsc::UnboundedSender<io::Error>,
    work: impl FnOnce(),
) -> io::Result<()> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).map_err(|_| {
        let _ = failed.send(io::Error::other("Driver panicked"));
        io::Error::other("Driver panicked")
    })
}

pub(crate) async fn join(
    driver: thread::JoinHandle<io::Result<()>>,
    deadline: tokio::time::Instant,
) -> io::Result<bool> {
    let (send, finished) = tokio::sync::oneshot::channel();
    // A blocked provider may outlive the server's Tokio runtime.
    thread::Builder::new()
        .name("driver-join".into())
        .spawn(move || {
            let result = driver
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Driver panicked")));
            let _ = send.send(result);
        })?;
    match tokio::time::timeout_at(deadline, finished).await {
        Ok(result) => {
            result.map_err(io::Error::other)??;
            Ok(true)
        }
        Err(_) => Ok(false),
    }
}

/// In-process delivery through a driver's registered request addresses.
pub struct DriverContext<A: 'static> {
    writer: WriterHandle<A>,
    watcher: usize,
    log: Log,
    addresses: Vec<&'static str>,
    store_id: [u8; 16],
    failed: tokio::sync::mpsc::UnboundedSender<io::Error>,
}

impl<A: Served> DriverContext<A> {
    pub fn store_id(&self) -> [u8; 16] {
        self.store_id
    }

    pub fn is_stopping(&self) -> bool {
        self.writer.drivers_stopping()
    }

    pub fn durable_sequence(&self) -> u64 {
        self.writer.durable_sequence()
    }

    /// Reads the writer's clamped clock in milliseconds since the epoch.
    pub fn now(&self) -> Result<u64, RunError> {
        self.writer.driver_now()
    }

    /// Waits for durability to advance or the app clock to reach the deadline.
    pub fn wait_past(&self, sequence: u64, deadline: Option<u64>) -> Wake {
        self.wait_past_or(sequence, deadline, || false)
    }

    /// Also wakes when a driver worker has local work for the caller.
    /// The readiness check must not call back into the writer.
    pub fn wait_past_or(
        &self,
        sequence: u64,
        deadline: Option<u64>,
        mut ready: impl FnMut() -> bool,
    ) -> Wake {
        self.writer
            .wait_past(self.watcher, sequence, deadline, &mut ready)
    }

    /// Wakes a readiness check after publishing local work.
    pub fn notify(&self) {
        self.writer.notify_driver(self.watcher);
    }

    /// Reports a coordinator panic before joining its scoped workers.
    pub fn with_workers<'env>(
        &'env self,
        work: impl for<'scope> FnOnce(&'scope thread::Scope<'scope, 'env>),
    ) {
        thread::scope(|scope| {
            let _ = run(&self.failed, || work(scope));
        });
    }

    /// Starts a scoped worker whose failure stops the server.
    pub fn spawn_worker<'scope>(
        &'scope self,
        scope: &'scope thread::Scope<'scope, '_>,
        work: impl FnOnce() + Send + 'scope,
    ) -> io::Result<()> {
        thread::Builder::new()
            .name("driver-worker".into())
            .spawn_scoped(scope, || {
                self.log.route_panics();
                let _ = run(&self.failed, work);
            })
            .map(|_| ())
            .inspect_err(|error| {
                let _ = self.failed.send(io::Error::other(error.to_string()));
            })
    }

    /// Records an unexpected reply or delivery error in the server log.
    pub fn log_error(&self, error: impl std::fmt::Display) {
        self.log.write(format_args!("{error}"));
    }

    /// Delivers a request and waits for a durable reply. Stops admitting work at shutdown.
    pub fn request(&self, address: &str, input: Value) -> Result<Reply<Value, Code>, RunError> {
        self.deliver(address, input, crate::writer::DriverDelivery::Work)
    }

    /// Reports an in-flight outcome, including during graceful shutdown.
    pub fn report(&self, address: &str, input: Value) -> Result<Reply<Value, Code>, RunError> {
        self.deliver(address, input, crate::writer::DriverDelivery::Report)
    }

    fn deliver(
        &self,
        address: &str,
        input: Value,
        delivery: crate::writer::DriverDelivery,
    ) -> Result<Reply<Value, Code>, RunError> {
        let request = A::requests()
            .iter()
            .find(|request| request.address == address && self.addresses.contains(&request.address))
            .ok_or(RunError::Unregistered)?;
        self.writer.deliver(request, input, delivery)
    }
}

pub(crate) fn check<A: Served>(
    http: &[&str],
    drivers: &[Driver<A>],
    test_only: &[&'static str],
) -> Vec<ExposureIssue> {
    let driver_addresses = || {
        drivers
            .iter()
            .flat_map(|driver| driver.addresses.iter().copied())
    };
    let mut issues = Vec::new();
    for request in A::requests() {
        let count = usize::from(http.contains(&request.address))
            + driver_addresses()
                .filter(|address| *address == request.address)
                .count();
        let test_only = test_only.contains(&request.address);
        match (count, test_only) {
            (0, false) => issues.push(ExposureIssue::Unserved(request.address)),
            (2.., _) => issues.push(ExposureIssue::MultipleTransports(request.address)),
            (1, true) => issues.push(ExposureIssue::TestOnlyServed(request.address)),
            _ => {}
        }
    }
    for address in driver_addresses().chain(test_only.iter().copied()) {
        if !A::requests()
            .iter()
            .any(|request| request.address == address)
        {
            issues.push(ExposureIssue::UnknownRequest(address));
        }
    }
    issues
}
