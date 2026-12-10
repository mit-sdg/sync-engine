use super::*;

pub(super) fn with_pool<A: Served>(
    workers: &Workers<'_, A>,
    count: usize,
    queue: mpsc::Receiver<RequestWork<A>>,
    writer: impl FnOnce() -> Result<(), ServeError>,
) -> Result<(), ServeError> {
    let queue = Mutex::new(queue);
    thread::scope(|scope| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            for _ in 0..count {
                let queue = &queue;
                thread::Builder::new()
                    .name("app-reader".into())
                    .spawn_scoped(scope, move || {
                        APP_THREAD.set(true);
                        workers.log.route_panics();
                        let result = catch_unwind(AssertUnwindSafe(|| run(workers, queue)));
                        if !matches!(result, Ok(Ok(()))) {
                            workers.release.fail();
                            workers.admission.close();
                            workers
                                .log
                                .write(format_args!("application reader stopped"));
                        }
                    })?;
            }
            writer()
        }))
        .unwrap_or(Err(ServeError::WriterStopped));
        if result.is_err() {
            workers.release.fail();
        }
        workers.admission.close();
        result
    })?;
    if workers.release.failed() {
        return Err(ServeError::WriterStopped);
    }
    Ok(())
}

fn run<A: Served>(
    workers: &Workers<'_, A>,
    queue: &Mutex<mpsc::Receiver<RequestWork<A>>>,
) -> Result<(), ServeError> {
    loop {
        if workers.release.failed() {
            return Ok(());
        }
        let work = queue
            .lock()
            .map_err(|_| ServeError::WriterStopped)?
            .blocking_recv();
        let Some(work) = work else { return Ok(()) };
        let Some(read) = work.request.reader() else {
            return Err(ServeError::WriterStopped);
        };
        if !work.ready(workers.release) {
            let _ = work.reply.send(None);
            continue;
        }
        let app = workers.read_request()?;
        if !work.claim(workers.release) {
            let _ = work.reply.send(None);
            continue;
        }
        let watermark = app.sequences().committed;
        let now = workers.now(app.committed_now())?;
        let reply = read(&app, now, &work.input);
        drop(app);
        workers.release.register(
            watermark,
            work.answer(RequestReply::Fresh(reply), now, 0, workers.log),
        );
    }
}
