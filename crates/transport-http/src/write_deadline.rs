use std::{
    future::Future,
    io::{self, IoSlice},
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use hyper::rt::{Read, ReadBufCursor, Write};
use tokio::time::{Instant, Sleep};

pub(crate) struct WriteDeadline<'a, T> {
    inner: T,
    timer: Pin<&'a mut Sleep>,
    timeout: Duration,
    writing: bool,
}

impl<'a, T> WriteDeadline<'a, T> {
    pub fn new(inner: T, timer: Pin<&'a mut Sleep>, timeout: Duration) -> Self {
        Self {
            inner,
            timer,
            timeout,
            writing: false,
        }
    }

    fn check(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        if self.timer.as_mut().poll(cx).is_ready() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(())
    }

    fn start_write(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        if !self.writing {
            self.timer.as_mut().reset(Instant::now() + self.timeout);
            self.writing = true;
        }
        self.check(cx)
    }
}

impl<T: Read + Unpin> Read for WriteDeadline<'_, T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: ReadBufCursor<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<T: Write + Unpin> Write for WriteDeadline<'_, T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.start_write(cx)?;
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        self.start_write(cx)?;
        Pin::new(&mut self.inner).poll_write_vectored(cx, bufs)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if self.writing {
            self.check(cx)?;
        }
        std::task::ready!(Pin::new(&mut self.inner).poll_flush(cx))?;
        self.writing = false;
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use std::{future::poll_fn, pin::pin};

    use super::*;

    struct StalledWriter;

    impl Write for StalledWriter {
        fn poll_write(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            _: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Pending
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    #[test]
    fn a_stalled_response_write_wakes_at_the_deadline() {
        crate::tests::runtime().block_on(async {
            tokio::time::pause();
            let timeout = Duration::from_secs(2);
            let start = Instant::now();
            let mut timer = pin!(tokio::time::sleep(Duration::ZERO));
            let mut writer = pin!(WriteDeadline::new(StalledWriter, timer.as_mut(), timeout));
            let mut first = true;
            let write = poll_fn(|cx| {
                let result = writer.as_mut().poll_write(cx, b"response");
                if std::mem::take(&mut first) {
                    assert!(result.is_pending());
                }
                result
            });
            let error = tokio::time::timeout(timeout + Duration::from_secs(1), write)
                .await
                .unwrap()
                .unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::TimedOut);
            assert!((timeout..=timeout + Duration::from_millis(1)).contains(&start.elapsed()));
        });
    }
}
