use std::time::Duration;

use engine::{
    Fault, Reply, Request, Served, TraceId,
    application::{AfterOutcome, Traces},
    wire::Shape,
};

pub const WAIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct App {
    traces: Traces,
}

impl Served for App {
    fn store_id(&self) -> Option<[u8; 16]> {
        None
    }

    fn has_pending_after(&self) -> bool {
        false
    }

    fn requests() -> &'static [Request<Self>] {
        static REQUESTS: std::sync::LazyLock<[Request<App>; 1]> = std::sync::LazyLock::new(|| {
            [Request::read(
                "fault",
                "fault",
                &[],
                Shape::Null,
                Shape::Null,
                |app: &App, now, _| {
                    Reply::Faulted(app.traces.record(Fault::execution("test"), now, 0))
                },
            )]
        });
        REQUESTS.as_slice()
    }

    fn run_after_with(
        &mut self,
        _: impl FnMut(&mut engine::Store) -> Option<(u64, u64)>,
    ) -> Vec<AfterOutcome> {
        Vec::new()
    }

    fn trace(&self, id: TraceId) -> Option<Fault> {
        self.traces.get(id)
    }
}

pub fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
