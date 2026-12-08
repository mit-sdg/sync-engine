use std::{
    cell::RefCell,
    fmt,
    io::{self, Write},
    panic,
    sync::{
        Arc, Weak,
        atomic::{AtomicU64, Ordering},
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    thread,
    time::Duration,
};
pub(crate) const FLUSH_TIMEOUT: Duration = Duration::from_millis(100);

#[derive(Clone)]
pub(crate) struct Log(Arc<LogQueue>);

struct LogQueue {
    lines: SyncSender<String>,
    dropped: Arc<AtomicU64>,
}

thread_local! {
    static PANIC_LOG: RefCell<Weak<LogQueue>> = const { RefCell::new(Weak::new()) };
}

/// Routes panics through the bounded log. Install once at process startup.
pub fn install_panic_hook() {
    let fallback = Log::start(io::stderr(), || {}).ok();
    panic::set_hook(Box::new(move |info| {
        let routed = PANIC_LOG
            .try_with(|slot| slot.borrow().upgrade())
            .ok()
            .flatten()
            .map(Log);
        if let Some(log) = routed.as_ref().or(fallback.as_ref()) {
            let message = info.payload_as_str().unwrap_or("non-text payload");
            let message = &message[..message.floor_char_boundary(256)];
            if let Some(location) = info.location() {
                log.write(format_args!("panic at {location}: {message:?}"));
            } else {
                log.write(format_args!("panic: {message:?}"));
            }
        }
    }));
}

/// Writes a fatal diagnostic to stderr with a bounded flush.
pub fn report_fatal(message: fmt::Arguments<'_>) {
    let (finished, done) = sync_channel(1);
    if let Ok(log) = Log::start(io::stderr(), move || {
        let _ = finished.send(());
    }) {
        log.write(message);
        drop(log);
        let _ = done.recv_timeout(FLUSH_TIMEOUT);
    }
}

impl Log {
    pub fn route_panics(&self) {
        PANIC_LOG.with(|log| log.replace(Arc::downgrade(&self.0)));
    }

    pub fn start(
        mut sink: impl Write + Send + 'static,
        finished: impl FnOnce() + Send + 'static,
    ) -> io::Result<Self> {
        let (lines, pending) = sync_channel::<String>(256);
        let dropped = Arc::new(AtomicU64::new(0));
        let missed = Arc::clone(&dropped);
        thread::Builder::new()
            .name("http-log".into())
            .spawn(move || {
                let report_dropped = |sink: &mut dyn Write| {
                    let count = missed.swap(0, Ordering::Relaxed);
                    if count > 0 {
                        let _ = writeln!(sink, "HTTP log lines dropped={count}");
                    }
                };
                for line in pending {
                    let _ = writeln!(sink, "{line}");
                    report_dropped(&mut sink);
                }
                report_dropped(&mut sink);
                let _ = sink.flush();
                finished();
            })?;
        Ok(Self(Arc::new(LogQueue { lines, dropped })))
    }

    pub fn write(&self, message: fmt::Arguments<'_>) {
        if let Err(TrySendError::Full(_)) = self.0.lines.try_send(message.to_string()) {
            self.0.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}
