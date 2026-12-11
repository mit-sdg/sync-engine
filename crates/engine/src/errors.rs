use std::{error::Error, fmt};

use crate::{
    DispatchTrace, RowRef, TraceId,
    persistence::{JournalLocation, LoadError},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Promise {
    SetMember,
    Required,
    SubsetMember,
    Unique,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    Promise(Promise),
    AmbiguousLookup,
    WrongStore,
    NoReservation,
    MissingMember,
    IdentityExhausted,
    EntropyUnavailable,
    UnhandledRefusal,
    Execution,
    SiblingWrite,
    UnsetAtStartup,
    InvalidOutput,
    InvalidWireAnswer,
    PersistenceLoad,
    Journal,
}

/// The id and flow inputs recorded for a fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaultReplay {
    pub id: TraceId,
    pub now: u64,
    pub seed: u64,
}

/// A fault that prevents a flow from committing.
///
/// ```compile_fail,E0639
/// use engine::{Fault, FaultKind};
/// let _ = Fault { kind: FaultKind::MissingMember, ..Fault::execution("Items") };
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: FaultKind,
    pub declaration: &'static str,
    pub members: Vec<RowRef>,
    pub dispatch: Option<DispatchTrace>,
    details: Option<Box<FaultDetails>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FaultDetails {
    persistence: Option<Box<LoadError>>,
    replay: Option<FaultReplay>,
    location: Option<JournalLocation>,
}

impl Fault {
    /// The inputs saved with this fault's trace.
    pub fn replay(&self) -> Option<FaultReplay> {
        self.details.as_ref()?.replay
    }

    pub(crate) fn record_replay(&mut self, replay: FaultReplay) {
        self.details.get_or_insert_with(Box::default).replay = Some(replay);
    }

    /// An execution failure in an application composition.
    pub fn execution(declaration: &'static str) -> Self {
        Self::at(FaultKind::Execution, declaration)
    }

    pub fn invalid_output(part: &'static str) -> Self {
        Self::at(FaultKind::InvalidOutput, part)
    }

    pub(crate) fn at(kind: FaultKind, declaration: &'static str) -> Self {
        Self::new(kind, declaration, vec![])
    }

    pub(crate) fn new(kind: FaultKind, declaration: &'static str, members: Vec<RowRef>) -> Self {
        let mut named = Vec::new();
        for member in members {
            if !named.contains(&member) {
                named.push(member);
            }
        }
        Self {
            kind,
            declaration,
            members: named,
            dispatch: None,
            details: None,
        }
    }

    pub(crate) fn persistence(kind: FaultKind, detail: LoadError) -> Self {
        let mut fault = Self::at(kind, "persistence");
        fault.details.get_or_insert_with(Box::default).persistence = Some(Box::new(detail));
        fault
    }

    /// The typed persistence failure, if this fault came from persistence.
    pub fn persistence_error(&self) -> Option<&LoadError> {
        self.details.as_ref()?.persistence.as_deref()
    }

    pub(crate) fn with_location(mut self, location: Option<JournalLocation>) -> Self {
        if let Some(location) = location {
            self.details.get_or_insert_with(Box::default).location = Some(location);
        }
        self
    }

    pub(crate) fn unhandled(trace: DispatchTrace) -> Self {
        let mut fault = Self::at(FaultKind::UnhandledRefusal, trace.action);
        fault.dispatch = Some(trace);
        fault
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self.kind {
            FaultKind::Promise(Promise::SetMember) => "Referenced member is not in its set",
            FaultKind::Promise(Promise::Required) => "Required state is missing",
            FaultKind::Promise(Promise::SubsetMember) => "Referenced member is not in its subset",
            FaultKind::Promise(Promise::Unique) => "Members share a unique key",
            FaultKind::AmbiguousLookup => "Unique lookup found more than one member",
            FaultKind::WrongStore => "State belongs to another store",
            FaultKind::NoReservation => "No unfilled reservation for this identity",
            FaultKind::MissingMember => "No such member to change",
            FaultKind::IdentityExhausted => "Identity numbers exhausted",
            FaultKind::EntropyUnavailable => "Secure entropy unavailable",
            FaultKind::UnhandledRefusal => "Unhandled action refusal",
            FaultKind::Execution => "Composition execution failed",
            FaultKind::InvalidWireAnswer => "Answer contains an integer outside the wire range",
            FaultKind::InvalidOutput => "Concept returned a non-member",
            FaultKind::UnsetAtStartup => "Identity singleton not yet set by startup",
            FaultKind::PersistenceLoad => "Stored state could not be loaded",
            FaultKind::Journal => "Application journal failed",
            FaultKind::SiblingWrite => "Sibling reactions wrote different values",
        };
        if let Some(location) = self
            .details
            .as_ref()
            .and_then(|details| details.location.as_ref())
        {
            write!(f, "{location}: ")?;
        }
        write!(f, "{reason} ({})", self.declaration)?;
        if let Some(detail) = self
            .details
            .as_ref()
            .and_then(|details| details.persistence.as_ref())
        {
            write!(f, ": {detail}")?;
        }
        if let Some(trace) = &self.dispatch {
            write!(f, ": {}", trace.code)?;
            for reaction in &trace.reaction_path {
                write!(f, " / {reaction}")?;
            }
        }
        for member in &self.members {
            f.write_str(": ")?;
            member.write(
                f,
                self.members
                    .iter()
                    .any(|other| member.label_collides(other)),
            )?;
        }
        Ok(())
    }
}

impl Error for Fault {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.persistence_error().map(|error| error as &dyn Error)
    }
}

impl From<LoadError> for Fault {
    fn from(error: LoadError) -> Self {
        Self::persistence(FaultKind::PersistenceLoad, error)
    }
}
