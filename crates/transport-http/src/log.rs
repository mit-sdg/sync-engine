use std::{
    fmt,
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    thread,
};
use tokio::sync::oneshot;

#[derive(Clone)]
pub(crate) struct Log {
    lines: SyncSender<String>,
    dropped: Arc<AtomicU64>,
}

impl Log {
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
        Ok((Self { lines, dropped }, done))
    }

    pub fn write(&self, message: fmt::Arguments<'_>) {
        if let Err(TrySendError::Full(_)) = self.lines.try_send(message.to_string()) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}
