use crate::{Failure, Fault};

/// A declared code named by the app.
pub type Code = &'static str;

/// The result of calling an action and running its reactions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call<T, R> {
    Done(T),
    Refused(R),
    Aborted(Code),
    Faulted,
}

/// A refusal that escaped a reaction without a handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispatchTrace {
    pub action: &'static str,
    pub code: Code,
    pub reaction_path: Vec<&'static str>,
}

/// An id assigned to an application fault or journal record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TraceId(pub u64);

/// A request result that still needs to pass the commit checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestEnd<T, E> {
    Answer(T),
    CommitError(E),
}

/// A request's reply after the flow has ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply<T, E> {
    Answered(T),
    Failed(E),
    CommittedError(E),
    Faulted(TraceId),
}

impl<T, E> Reply<T, E> {
    /// Records a fault if the flow could not commit.
    pub fn from_flow(
        result: Result<RequestEnd<T, E>, Failure<E>>,
        record: impl FnOnce(Fault) -> TraceId,
    ) -> Self {
        match result {
            Ok(RequestEnd::Answer(answer)) => Self::Answered(answer),
            Ok(RequestEnd::CommitError(error)) => Self::CommittedError(error),
            Err(Failure::Refused(error)) => Self::Failed(error),
            Err(Failure::Fault(fault)) => Self::Faulted(record(fault)),
        }
    }
}
