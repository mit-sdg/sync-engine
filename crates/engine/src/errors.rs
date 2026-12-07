use std::{error::Error, fmt};

use crate::{DispatchTrace, RowRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Promise {
    SetMember,
    Required,
    SubsetMember,
    Containment,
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
}

/// A fault that prevents a flow from committing.
///
/// ```compile_fail,E0639
/// use engine::{Fault, FaultKind};
/// let _ = Fault { kind: FaultKind::MissingMember, declaration: "Items", members: vec![], dispatch: None };
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: FaultKind,
    pub declaration: &'static str,
    pub members: Vec<RowRef>,
    pub dispatch: Option<DispatchTrace>,
}

impl Fault {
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
        }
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
            FaultKind::Promise(Promise::Containment) => "Containment is broken",
            FaultKind::Promise(Promise::Unique) => "Members share a unique key",
            FaultKind::AmbiguousLookup => "Unique lookup found more than one member",
            FaultKind::WrongStore => "State belongs to another store",
            FaultKind::NoReservation => "No unfilled reservation for this identity",
            FaultKind::MissingMember => "No such member to change",
            FaultKind::IdentityExhausted => "Identity numbers exhausted",
            FaultKind::EntropyUnavailable => "Secure entropy unavailable",
            FaultKind::UnhandledRefusal => "Unhandled action refusal",
            FaultKind::Execution => "Composition execution failed",
            FaultKind::InvalidOutput => "Concept returned a non-member",
            FaultKind::UnsetAtStartup => "Identity singleton not yet set by startup",
            FaultKind::SiblingWrite => "Sibling reactions wrote different values",
        };
        write!(f, "{reason} ({})", self.declaration)?;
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

impl Error for Fault {}
