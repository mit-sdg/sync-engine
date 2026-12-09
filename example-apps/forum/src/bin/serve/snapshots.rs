use std::{
    io,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use forum::generated::App;
use transport_http::{RunError, Settings, WriterHandle, report_fatal};

const DAY_MILLIS: u64 = 24 * 60 * 60 * 1_000;
const POLL: Duration = Duration::from_secs(1);

enum Event {
    Listening(WriterHandle<App>),
    Stop,
}

pub(super) struct Schedule {
    events: Sender<Event>,
    thread: Option<JoinHandle<()>>,
}

impl Schedule {
    pub(super) fn start(settings: &mut Settings<App>, limit: u64) -> io::Result<Self> {
        let (events, receive) = mpsc::channel();
        let listening = events.clone();
        let thread = thread::Builder::new()
            .name("forum-snapshots".into())
            .spawn(move || {
                if let Ok(Event::Listening(writer)) = receive.recv() {
                    while let Err(RecvTimeoutError::Timeout) = receive.recv_timeout(POLL) {
                        match writer.run_shared(move |app, now, _| {
                            let Some(growth) = app.log_growth() else {
                                return Ok(None);
                            };
                            if growth.bytes < limit && now.saturating_sub(growth.since) < DAY_MILLIS {
                                return Ok(None);
                            }
                            let started = Instant::now();
                            app.checkpoint().map_err(|_| ())?;
                            Ok::<_, ()>(Some((growth.bytes, started.elapsed())))
                        }) {
                            Ok(Ok(Some((bytes, pause)))) => {
                                report_fatal(format_args!(
                                    "Forum snapshot saved after {bytes} log bytes, writer paused {:.3} ms",
                                    pause.as_secs_f64() * 1_000.0
                                ));
                            }
                            Ok(Ok(None)) | Err(RunError::Full | RunError::Unavailable) => {}
                            Ok(Err(_)) | Err(RunError::Stopped | RunError::Reentrant | RunError::Unregistered) => break,
                        }
                    }
                }
            })?;
        settings.on_listening = Box::new(move |_, writer| {
            let _ = listening.send(Event::Listening(writer));
        });
        Ok(Self {
            events,
            thread: Some(thread),
        })
    }
}

impl Drop for Schedule {
    fn drop(&mut self) {
        let _ = self.events.send(Event::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
