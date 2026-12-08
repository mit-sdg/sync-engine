use std::time::Duration;

use engine::{
    Fault, Reply, Request, Served, TraceId,
    application::{AfterOutcome, record_trace},
    wire::{Shape, WireCx},
};

pub const WAIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct App {
    traces: Vec<Fault>,
    wire: WireCx,
}

impl Served for App {
    fn requests() -> &'static [Request<Self>] {
        static REQUESTS: std::sync::LazyLock<[Request<App>; 1]> = std::sync::LazyLock::new(|| {
            [Request::new(
                "fault",
                "fault",
                &[],
                Shape::Null,
                Shape::Null,
                false,
                |app: &mut App, now, seed, _| {
                    Reply::Faulted(record_trace(
                        &mut app.traces,
                        Fault::execution("test"),
                        now,
                        seed,
                    ))
                },
            )]
        });
        REQUESTS.as_slice()
    }

    fn run_after_with(&mut self, _: impl FnMut() -> Option<(u64, u64)>) -> Vec<AfterOutcome> {
        Vec::new()
    }

    fn wire(&self) -> &WireCx {
        &self.wire
    }

    fn trace(&self, id: TraceId) -> Option<&Fault> {
        self.traces.get(id.0 as usize)
    }
}

pub fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
