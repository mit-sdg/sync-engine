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
};
use tokio::sync::oneshot;

#[derive(Clone)]
pub(crate) struct Log(Arc<LogQueue>);

struct LogQueue {
    lines: SyncSender<String>,
    dropped: Arc<AtomicU64>,
}

thread_local! {
    static PANIC_LOG: RefCell<Weak<LogQueue>> = const { RefCell::new(Weak::new()) };
}

/// Routes panics on server threads through the bounded log. Install once at process startup.
pub fn install_panic_hook() {
    panic::set_hook(Box::new(|info| {
        let _ = PANIC_LOG.try_with(|log| {
            if let Some(log) = log.borrow().upgrade() {
                if let Some(location) = info.location() {
                    Log(log).write(format_args!("panic at {location}"));
                } else {
                    Log(log).write(format_args!("panic on HTTP server thread"));
                }
            }
        });
    }));
}

impl Log {
    pub fn route_panics(&self) {
        PANIC_LOG.with(|log| log.replace(Arc::downgrade(&self.0)));
    }

    pub fn start(
        mut sink: impl Write + Send + 'static,
    ) -> io::Result<(Self, oneshot::Receiver<()>)> {
        let (lines, pending) = sync_channel::<String>(256);
        let dropped = Arc::new(AtomicU64::new(0));
        let missed = Arc::clone(&dropped);
        let (finished, done) = oneshot::channel();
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
                let _ = finished.send(());
            })?;
        Ok((Self(Arc::new(LogQueue { lines, dropped })), done))
    }

    pub fn write(&self, message: fmt::Arguments<'_>) {
        if let Err(TrySendError::Full(_)) = self.0.lines.try_send(message.to_string()) {
            self.0.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}
