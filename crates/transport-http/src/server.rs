use std::{
    future::{Future, poll_fn},
    io,
    net::Ipv6Addr,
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
    header::{self, HeaderValue},
    http::uri::Authority,
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{Semaphore, watch},
    task::JoinSet,
    time,
};

use crate::{
    Contract, ServeError, Settings,
    http::Http,
    log::Log,
    writer::{self, Entropy},
};

/// Serves until a shutdown signal or future, then drains the writer.
pub fn serve<A: Served>(
    start: impl FnOnce(u64, u64, Entropy) -> Result<A, Fault> + Send + 'static,
    contract: Contract,
    settings: Settings<A>,
    shutdown: impl Future<Output = ()>,
) -> Result<(), ServeError> {
    serve_with_log(start, contract, settings, shutdown, io::stderr())
}

fn serve_with_log<A: Served>(
    start: impl FnOnce(u64, u64, Entropy) -> Result<A, Fault> + Send + 'static,
    contract: Contract,
    settings: Settings<A>,
    shutdown: impl Future<Output = ()>,
    sink: impl io::Write + Send + 'static,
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
    if settings.connection_limit == 0 || settings.body_limit == 0 {
        return Err(ServeError::Settings(
            "Connection and body limits must be nonzero",
        ));
    }
    let now = time::Instant::now();
    for duration in [
        settings.header_timeout,
        settings.body_timeout,
        settings.queue_timeout,
    ] {
        if duration.is_zero()
            || duration.as_millis() >= u128::from(u64::MAX - 2)
            || now.checked_add(duration).is_none()
        {
            return Err(ServeError::Settings(
                "Timeout is outside the supported range",
            ));
        }
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let signals = signals()?;
            let listener = TcpListener::bind(settings.bind).await?;
            let bound = listener.local_addr()?;
            let (log, log_done) = Log::start(sink)?;
            let writer::Writer {
                handle,
                mut done,
                thread,
            } = writer::spawn(
                start,
                settings.queue_size,
                writer::Sources::new(settings.clock, settings.seed),
                log.clone(),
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
                log,
                connection_failed: AtomicBool::new(false),
            });
            let (closing, close) = watch::channel(false);
            let mut connections = JoinSet::new();
            let mut stop = pin!(race(shutdown, signals));
            let mut writer_result = None;
            let mut accept_retry = pin!(time::sleep(Duration::ZERO));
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
                    if let Poll::Ready(Some(result)) = connections.poll_join_next(cx) {
                        return Poll::Ready(Event::Connection(result));
                    }
                    // Each task holds its admission slot until it is reaped.
                    if connections.len() < settings.connection_limit
                        && accept_retry.as_mut().poll(cx).is_ready()
                    {
                        listener.poll_accept(cx).map(Event::Accepted)
                    } else {
                        Poll::Pending
                    }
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
                    Event::Connection(result) => observe_connection(&http, result),
                    Event::Accepted(Err(error)) => {
                        http.log.write(format_args!("HTTP accept failed: {error}"));
                        accept_retry
                            .as_mut()
                            .reset(time::Instant::now() + Duration::from_millis(50));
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
                while let Some(result) = connections.join_next().await {
                    observe_connection(&http, result);
                }
            })
            .await;
            connections.abort_all();
            while let Some(result) = connections.join_next().await {
                observe_connection(&http, result);
            }
            let connection_failed = http.connection_failed.load(Ordering::Relaxed);
            drop(http);
            let joined = thread.join().map_err(|_| ServeError::WriterStopped);
            // Flush ordinary sinks without letting a stalled sink hold shutdown.
            let _ = time::timeout(Duration::from_millis(100), log_done).await;
            result.and(writer_result).and(joined)?;
            if connection_failed {
                return Err(ServeError::ConnectionStopped);
            }
            Ok(())
        })
}

enum Event {
    Stop(std::io::Result<()>),
    Writer(Result<(), ServeError>),
    Accepted(io::Result<(TcpStream, std::net::SocketAddr)>),
    Connection(Result<(), tokio::task::JoinError>),
}

fn observe_connection<A>(http: &Http<A>, result: Result<(), tokio::task::JoinError>) {
    if let Err(error) = result
        && !error.is_cancelled()
    {
        http.connection_failed.store(true, Ordering::Relaxed);
        http.log
            .write(format_args!("HTTP connection task failed: {error}"));
    }
}

fn origin_header(origin: &str) -> Result<HeaderValue, ServeError> {
    const ERROR: &str = "Origins must be exact HTTP or HTTPS origins";
    let (scheme, authority) = origin
        .split_once("://")
        .ok_or(ServeError::Settings(ERROR))?;
    let parsed: Authority = authority.parse().map_err(|_| ServeError::Settings(ERROR))?;
    let host = parsed.host();
    let valid_host = if let Some(ip) = host.strip_prefix('[').and_then(|ip| ip.strip_suffix(']')) {
        ip.parse::<Ipv6Addr>().is_ok()
    } else {
        !host.is_empty()
            && host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte))
    };
    let port = authority.strip_prefix(host).and_then(|suffix| {
        if suffix.is_empty() {
            Some(())
        } else {
            let digits = suffix.strip_prefix(':')?;
            (digits.bytes().all(|byte| byte.is_ascii_digit()) && digits.parse::<u16>().is_ok())
                .then_some(())
        }
    });
    if !matches!(scheme, "http" | "https") || !valid_host || port.is_none() {
        return Err(ServeError::Settings(ERROR));
    }
    HeaderValue::from_str(origin).map_err(|_| ServeError::Settings(ERROR))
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

#[cfg(test)]
mod tests;
