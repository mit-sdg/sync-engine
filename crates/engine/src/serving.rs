use crate::{
    Code, Fault, Reply, Store, TraceId,
    application::AfterOutcome,
    wire::{Shape, Value},
};

/// A request in an application's wire registry.
pub struct Request<A> {
    pub name: &'static str,
    pub address: &'static str,
    pub errors: &'static [Code],
    pub committed_errors: &'static [Code],
    pub input: Shape,
    pub answer: Shape,
    pub writes: bool,
    invoke: fn(&mut A, u64, u64, &Value) -> Reply<Value, Code>,
}

impl<A> Request<A> {
    pub fn new(
        name: &'static str,
        address: &'static str,
        errors: &'static [Code],
        input: Shape,
        answer: Shape,
        writes: bool,
        invoke: fn(&mut A, u64, u64, &Value) -> Reply<Value, Code>,
    ) -> Self {
        Self {
            name,
            address,
            errors,
            committed_errors: &[],
            input,
            answer,
            writes,
            invoke,
        }
    }

    /// Declares which request error codes can keep writes.
    pub fn with_committed_errors(mut self, codes: &'static [Code]) -> Self {
        self.committed_errors = codes;
        self
    }

    pub fn run(&self, app: &mut A, now: u64, seed: u64, input: &Value) -> Reply<Value, Code> {
        (self.invoke)(app, now, seed, input)
    }
}

/// Whether the caller syncs commits as a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitMode {
    Immediate,
    Grouped,
}

/// Committed and durable journal positions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommitSequences {
    pub committed: u64,
    pub durable: u64,
}

/// An application that can run wire requests for a transport.
pub trait Served: Sized + 'static {
    fn requests() -> &'static [Request<Self>];
    fn run_after(&mut self, now: u64, seed: u64) -> Vec<AfterOutcome> {
        self.run_after_with(|_| Some((now, seed)))
    }
    /// Calls the input source between after runs at the writer boundary.
    fn run_after_with(
        &mut self,
        next: impl FnMut(&mut Store) -> Option<(u64, u64)>,
    ) -> Vec<AfterOutcome>;
    fn set_commit_mode(&mut self, _mode: CommitMode) {}
    fn sequences(&self) -> CommitSequences {
        CommitSequences::default()
    }
    fn sync(&mut self) -> Result<u64, Fault> {
        Ok(0)
    }
    /// The fatal fault that stopped the application, if any.
    fn stopped(&self) -> Option<&Fault> {
        None
    }
    fn trace(&self, id: TraceId) -> Option<&Fault>;
}
