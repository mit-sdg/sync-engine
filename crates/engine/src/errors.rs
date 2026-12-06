use std::{error::Error, fmt};

use crate::RowRef;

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
    MissingSingleton,
    StartupOnly,
    StartupRequired,
    WrongStore,
    NoReservation,
    MissingMember,
    IdentityExhausted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: FaultKind,
    pub declaration: &'static str,
    pub members: Vec<RowRef>,
}

impl Fault {
    pub(crate) fn at(kind: FaultKind, declaration: &'static str) -> Self {
        Self::new(kind, declaration, vec![])
    }

    pub fn new(kind: FaultKind, declaration: &'static str, members: Vec<RowRef>) -> Self {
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
        }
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
            FaultKind::MissingSingleton => "Singleton has not been set",
            FaultKind::StartupOnly => "try_get is only available during startup",
            FaultKind::StartupRequired => "Startup has not committed",
            FaultKind::WrongStore => "State belongs to another store",
            FaultKind::NoReservation => "No unfilled reservation for this identity",
            FaultKind::MissingMember => "No such member to change",
            FaultKind::IdentityExhausted => "Identity numbers exhausted",
        };
        write!(f, "{reason} ({})", self.declaration)?;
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
