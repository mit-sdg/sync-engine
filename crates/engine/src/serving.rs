use crate::{
    Code, Fault, Reply, Store, TraceId,
    application::{AfterOutcome, REQUEST_KEY_INVALID, RequestKey},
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
    invoke: Invoke<A>,
    keyed: Option<KeyedRequest<A>>,
}

pub type ReadRequest<A> = fn(&A, u64, &Value) -> Reply<Value, Code>;
type WriteRequest<A> = fn(&mut A, u64, u64, &Value) -> Reply<Value, Code>;

type KeyedRequest<A> = fn(&mut A, (u64, u64), &Value, RequestKey) -> RequestReply;

/// A wire request's fresh reply or recorded outcome.
#[derive(Debug, PartialEq, Eq)]
pub enum RequestReply {
    Fresh(Reply<Value, Code>),
    Replayed(crate::RequestEnd<String, String>),
}

enum Invoke<A> {
    Read(ReadRequest<A>),
    Write(WriteRequest<A>),
}

impl<A> Request<A> {
    pub fn write(
        name: &'static str,
        address: &'static str,
        errors: &'static [Code],
        input: Shape,
        answer: Shape,
        invoke: WriteRequest<A>,
    ) -> Self {
        Self {
            name,
            address,
            errors,
            committed_errors: &[],
            input,
            answer,
            keyed: None,
            invoke: Invoke::Write(invoke),
        }
    }

    pub fn read(
        name: &'static str,
        address: &'static str,
        errors: &'static [Code],
        input: Shape,
        answer: Shape,
        invoke: ReadRequest<A>,
    ) -> Self {
        Self {
            name,
            address,
            errors,
            committed_errors: &[],
            input,
            answer,
            keyed: None,
            invoke: Invoke::Read(invoke),
        }
    }

    /// Whether the request uses the exclusive app path.
    ///
    /// ```compile_fail,E0615
    /// use engine::Request;
    /// fn change_access<A>(request: &mut Request<A>) {
    ///     request.writes = false;
    /// }
    /// ```
    pub fn writes(&self) -> bool {
        matches!(self.invoke, Invoke::Write(_))
    }

    pub fn reader(&self) -> Option<ReadRequest<A>> {
        match self.invoke {
            Invoke::Read(read) => Some(read),
            Invoke::Write(_) => None,
        }
    }

    /// Declares which request error codes can keep writes.
    pub fn with_committed_errors(mut self, codes: &'static [Code]) -> Self {
        self.committed_errors = codes;
        self
    }

    pub fn with_request_keys(mut self, invoke: KeyedRequest<A>) -> Self {
        self.keyed = Some(invoke);
        self
    }

    pub fn takes_request_key(&self) -> bool {
        self.writes() && self.keyed.is_some() && !self.answer.contains_credential()
    }

    pub fn run_keyed(
        &self,
        app: &mut A,
        time: (u64, u64),
        input: &Value,
        key: RequestKey,
    ) -> RequestReply {
        match self.keyed {
            Some(invoke) if self.takes_request_key() => invoke(app, time, input, key),
            _ => RequestReply::Fresh(Reply::Failed(REQUEST_KEY_INVALID)),
        }
    }

    pub fn run(&self, app: &mut A, now: u64, seed: u64, input: &Value) -> Reply<Value, Code> {
        match self.invoke {
            Invoke::Read(read) => read(app, now, input),
            Invoke::Write(write) => write(app, now, seed, input),
        }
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
pub trait Served: Sized + Send + Sync + 'static {
    /// Whether the application has any queued after runs.
    ///
    /// ```compile_fail,E0046
    /// use engine::{Fault, Request, Served, Store, TraceId, application::AfterOutcome};
    /// struct Adapter;
    /// impl Served for Adapter {
    ///     fn requests() -> &'static [Request<Self>] { &[] }
    ///     fn run_after_with(&mut self, _: impl FnMut(&mut Store) -> Option<(u64, u64)>)
    ///         -> Vec<AfterOutcome> { Vec::new() }
    ///     fn trace(&self, _: TraceId) -> Option<Fault> { None }
    ///     fn store_id(&self) -> Option<[u8; 16]> { None }
    /// }
    /// ```
    fn has_pending_after(&self) -> bool;
    fn requests() -> &'static [Request<Self>];
    fn run_after(&mut self, now: u64, seed: u64) -> Vec<AfterOutcome> {
        self.run_after_with(|_| Some((now, seed)))
    }
    /// Calls the input source between after runs at the writer boundary.
    fn run_after_with(
        &mut self,
        next: impl FnMut(&mut Store) -> Option<(u64, u64)>,
    ) -> Vec<AfterOutcome>;
    fn watch_concepts(&mut self, _concepts: &[&'static str]) {}
    fn concept_changes(&self) -> &[(&'static str, u64)] {
        &[]
    }
    fn set_commit_mode(&mut self, _mode: CommitMode) {}
    fn sequences(&self) -> CommitSequences {
        CommitSequences::default()
    }
    fn sync(&self) -> Result<u64, Fault> {
        Ok(0)
    }
    fn maintain_journal(&self, _now: u64) -> Result<(), Fault> {
        Ok(())
    }
    fn finish_journal(&self) -> Result<(), Fault> {
        Ok(())
    }
    /// The fatal fault that stopped the application, if any.
    fn stopped(&self) -> Option<&Fault> {
        None
    }
    fn trace(&self, id: TraceId) -> Option<Fault>;
    /// The identity of the loaded journal, if this app has one.
    fn store_id(&self) -> Option<[u8; 16]>;

    fn committed_now(&self) -> u64 {
        0
    }
}
