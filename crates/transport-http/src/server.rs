use std::{
    future::{Future, poll_fn},
    pin::pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::Poll,
    time::Duration,
};

use engine::{Fault, Served};
use hyper::{
    Uri,
    header::{self, HeaderValue},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{Semaphore, watch},
    task::JoinSet,
};

use crate::{
    Contract, ServeError, Settings,
    http::Http,
    writer::{self, Entropy},
};

/// Serves until a shutdown signal or future, then drains the writer.
pub fn serve<A: Served>(
    start: impl FnOnce(u64, u64, Entropy) -> Result<A, Fault> + Send + 'static,
    contract: Contract,
    settings: Settings<A>,
    shutdown: impl Future<Output = ()>,
) -> Result<(), ServeError> {
    let routes = contract.routes::<A>().map_err(ServeError::Contract)?;
    let origins = std::iter::once(&settings.public_origin)
        .chain(&settings.allowed_origins)
        .map(|origin| origin_header(origin))
        .collect::<Result<Vec<_>, _>>()?;
    if settings.queue_size == 0 || settings.queue_size > Semaphore::MAX_PERMITS {
        return Err(ServeError::Settings(
            "Queue size is outside Tokio's supported range",
        ));
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let signals = signals()?;
            let listener = TcpListener::bind(settings.bind).await?;
            let bound = listener.local_addr()?;
            let writer::Writer {
                handle,
                mut done,
                thread,
            } = writer::spawn(
                start,
                settings.queue_size,
                writer::Sources::new(settings.clock, settings.seed),
            )?;
            let http = Arc::new(Http {
                contract,
                routes,
                origins,
                credentials: settings.cross_origin_credentials,
                body_limit: settings.body_limit,
                body_timeout: settings.body_timeout,
                queue_timeout: settings.queue_timeout,
                writer: handle.clone(),
                trace: AtomicU64::new(0),
            });
            let (closing, close) = watch::channel(false);
            let mut connections = JoinSet::new();
            let mut stop = pin!(race(shutdown, signals));
            let mut writer_result = None;
            (settings.on_listening)(bound, handle.clone());
            let result = loop {
                let event = poll_fn(|cx| {
                    if let Poll::Ready(result) = stop.as_mut().poll(cx) {
                        return Poll::Ready(Event::Stop(result.err().unwrap_or(Ok(()))));
                    }
                    if writer_result.is_none()
                        && let Poll::Ready(result) = pin!(&mut done).poll(cx)
                    {
                        return Poll::Ready(Event::Writer(
                            result.unwrap_or(Err(ServeError::WriterStopped)),
                        ));
                    }
                    if connections.poll_join_next(cx).is_ready() && !connections.is_empty() {
                        cx.waker().wake_by_ref();
                    }
                    listener.poll_accept(cx).map(Event::Accepted)
                })
                .await;
                match event {
                    Event::Stop(result) => break result.map_err(ServeError::Io),
                    Event::Writer(result) => {
                        writer_result = Some(result);
                        if !handle.started() {
                            break Ok(());
                        }
                    }
                    Event::Accepted(Ok((stream, _))) => {
                        connections.spawn(connection(
                            stream,
                            Arc::clone(&http),
                            close.clone(),
                            settings.header_timeout,
                        ));
                    }
                    Event::Accepted(Err(error)) => {
                        writer::log(format_args!("HTTP accept failed: {error}"));
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            };
            handle.close();
            drop(listener);
            let _ = closing.send(true);
            let writer_result = match writer_result {
                Some(result) => result,
                None => done.await.unwrap_or(Err(ServeError::WriterStopped)),
            };
            // A slow reader must not keep shutdown open after the writer has drained.
            let _ = tokio::time::timeout(Duration::from_secs(1), async {
                while connections.join_next().await.is_some() {}
            })
            .await;
            connections.shutdown().await;
            let joined = thread.join().map_err(|_| ServeError::WriterStopped);
            result.and(writer_result).and(joined)
        })
}

enum Event {
    Stop(std::io::Result<()>),
    Writer(Result<(), ServeError>),
    Accepted(std::io::Result<(TcpStream, std::net::SocketAddr)>),
}

fn origin_header(origin: &str) -> Result<HeaderValue, ServeError> {
    let error = ServeError::Settings("Origins must be exact HTTP or HTTPS origins");
    let uri: Uri = origin.parse().map_err(|_| error)?;
    if !matches!(uri.scheme_str(), Some("http" | "https"))
        || !uri.authority().is_some_and(|authority| {
            !authority.as_str().contains('@')
                && origin.len()
                    == uri.scheme_str().map_or(0, str::len) + 3 + authority.as_str().len()
        })
    {
        return Err(ServeError::Settings(
            "Origins must be exact HTTP or HTTPS origins",
        ));
    }
    HeaderValue::from_str(origin).map_err(|_| ServeError::Settings("Invalid origin header"))
}

async fn connection<A: Served>(
    mut stream: TcpStream,
    http: Arc<Http<A>>,
    mut close: watch::Receiver<bool>,
    header_timeout: Duration,
) {
    let mut builder = http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(header_timeout);
    let close_after_reply = AtomicBool::new(false);
    {
        let service = service_fn(|request| async {
            let response = http.handle(request).await?;
            if response
                .headers()
                .get(header::CONNECTION)
                .is_some_and(|value| value == "close")
            {
                close_after_reply.store(true, Ordering::Relaxed);
            }
            Ok::<_, std::convert::Infallible>(response)
        });
        let mut conn = pin!(builder.serve_connection(TokioIo::new(&mut stream), service));
        if *close.borrow() || race(close.changed(), conn.as_mut()).await.is_ok() {
            conn.as_mut().graceful_shutdown();
            let _ = conn.await;
        }
    }
    if close_after_reply.into_inner() {
        // Leave Hyper's write-side FIN in place while the peer receives the rejection.
        let _ = tokio::time::timeout(Duration::from_millis(250), async {
            let mut discard = [0; 8192];
            while stream.readable().await.is_ok() {
                match stream.try_read(&mut discard) {
                    Ok(0) => break,
                    Ok(_) => tokio::task::consume_budget().await,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => break,
                }
            }
        })
        .await;
    }
}

async fn race<A, B>(
    first: impl Future<Output = A>,
    second: impl Future<Output = B>,
) -> Result<A, B> {
    let mut first = pin!(first);
    let mut second = pin!(second);
    poll_fn(|cx| match first.as_mut().poll(cx) {
        Poll::Ready(result) => Poll::Ready(Ok(result)),
        Poll::Pending => second.as_mut().poll(cx).map(Err),
    })
    .await
}

#[cfg(unix)]
fn signals() -> std::io::Result<impl Future<Output = std::io::Result<()>>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        let _ = race(interrupt.recv(), terminate.recv()).await;
        Ok(())
    })
}

#[cfg(not(unix))]
fn signals() -> std::io::Result<impl Future<Output = std::io::Result<()>>> {
    Ok(tokio::signal::ctrl_c())
}
