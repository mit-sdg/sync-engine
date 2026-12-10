//! Runtime operations shared by generated applications.

mod after;
pub(crate) use after::PENDING_AFTER;
mod request_key;
mod traces;
pub use after::{AfterOutcome, AfterQueue, FailedAfter};
pub use request_key::{
    EXPIRED as REQUEST_KEY_EXPIRED, INVALID as REQUEST_KEY_INVALID, KeyedEnd,
    REUSED as REQUEST_KEY_REUSED, RequestKey, Requesting,
};
pub use traces::Traces;

use crate::{
    Call, Code, Fault, FaultKind, Flow,
    wire::{Value, Wire, WireCx},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotFound {
    Member { call: &'static str, code: Code },
    Fault(Fault),
}
impl From<Fault> for NotFound {
    fn from(fault: Fault) -> Self {
        Self::Fault(fault)
    }
}
pub enum Exit {
    Aborted(Code),
    Read(NotFound),
    Faulted,
}
impl From<NotFound> for Exit {
    fn from(error: NotFound) -> Self {
        Self::Read(error)
    }
}
pub fn request_end<T>(flow: &Flow, result: Result<T, Exit>) -> Result<T, Code> {
    match result {
        Ok(answer) => Ok(answer),
        Err(Exit::Aborted(code) | Exit::Read(NotFound::Member { code, .. })) => Err(code),
        Err(Exit::Read(NotFound::Fault(fault))) => {
            flow.record_fault(fault);
            Err("InternalError")
        }
        Err(Exit::Faulted) => Err("InternalError"),
    }
}
pub fn reaction_end(flow: &mut Flow<'static>, result: Result<(), Exit>) -> Result<(), Exit> {
    match result {
        Err(Exit::Read(NotFound::Member { call, code })) => {
            flow.record_refusal(call, code);
            Err(Exit::Faulted)
        }
        Err(Exit::Read(NotFound::Fault(fault))) => {
            flow.record_fault(fault);
            Err(Exit::Faulted)
        }
        result => result,
    }
}
pub fn present<T>(value: Option<T>) -> Result<T, NotFound> {
    value.ok_or_else(|| Fault::execution("expected a present value").into())
}
pub fn literal<T: Wire>(value: Value, wire: &WireCx) -> Result<T, NotFound> {
    T::decode(&value, wire).map_err(|_| Fault::execution("composition literal").into())
}
pub fn owned<T: Clone>(value: &T) -> T {
    value.clone()
}
pub fn encode_answer(answer: impl Wire, wire: &WireCx, flow: &Flow) -> Value {
    let value = answer.encode(wire);
    if !value.has_only_safe_integers() {
        flow.record_fault(Fault::at(FaultKind::InvalidWireAnswer, "answer"));
    }
    value
}

pub fn call_end<T>(result: Result<(), Exit>, output: T) -> Call<T, Code> {
    match result {
        Ok(()) => Call::Done(output),
        Err(Exit::Aborted(code)) => Call::Aborted(code),
        Err(Exit::Read(_) | Exit::Faulted) => Call::Faulted,
    }
}
pub fn selection_fault(flow: &mut Flow<'static>, error: NotFound) -> Exit {
    match error {
        NotFound::Member { call, code } => flow.record_refusal(call, code),
        NotFound::Fault(fault) => flow.record_fault(fault),
    }
    Exit::Faulted
}
/// A former wire name for an identity origin.
pub struct OriginAlias<'a> {
    pub current: &'a str,
    pub original: &'a str,
}

pub fn register_origin(
    wire: &mut WireCx,
    name: &str,
    origin: crate::Origin,
    aliases: &Aliases<'_>,
) -> Result<(), Fault> {
    let stored = aliases.stored_names();
    for alias in aliases.origins.iter().filter(|alias| alias.current == name) {
        if crate::persistence::renamed(alias.original, &stored) == name {
            wire.register_origin(alias.original, origin)
                .map_err(|_| Fault::execution("wire origin alias"))?;
        }
    }
    for alias in aliases.stored {
        if let Some(suffix) = name.strip_prefix(alias.current)
            && (suffix.is_empty() || suffix.starts_with('.'))
        {
            let original = format!("{}{suffix}", alias.original);
            if crate::persistence::renamed(&original, &stored) == name {
                wire.register_origin(&original, origin)
                    .map_err(|_| Fault::execution("wire origin alias"))?;
            }
        }
    }
    wire.register_origin(name, origin)
        .map_err(|_| Fault::execution("wire origin"))
}
pub fn sum_counts(items: Vec<usize>) -> Result<usize, NotFound> {
    items
        .into_iter()
        .try_fold(0usize, usize::checked_add)
        .ok_or_else(|| Fault::execution("sum of counts overflowed").into())
}
pub fn read_result<T>(flow: &Flow, value: T) -> Result<T, NotFound> {
    flow.first_fault()
        .map_or(Ok(value), |fault| Err(fault.into()))
}
pub fn normalize_set<T: Clone + Eq + ::std::hash::Hash>(mut items: Vec<T>) -> Vec<T> {
    let mut seen = ::std::collections::HashSet::new();
    items.retain(|item| seen.insert(item.clone()));
    items
}
pub fn normalize_optional_set<T: Clone + Eq + ::std::hash::Hash>(
    items: Option<Vec<T>>,
) -> Option<Vec<T>> {
    items.map(normalize_set)
}

pub fn same_set<A, B>(left: &[A], right: &[B], equal: impl Fn(&A, &B) -> bool) -> bool {
    left.iter().all(|a| right.iter().any(|b| equal(a, b)))
        && right.iter().all(|b| left.iter().any(|a| equal(a, b)))
}
pub fn direct_result<T>(call: Call<T, Code>) -> Result<T, Code> {
    match call {
        Call::Done(output) => Ok(output),
        Call::Refused(code) | Call::Aborted(code) => Err(code),
        Call::Faulted => Err("InternalError"),
    }
}
pub fn direct_read<T>(result: Result<T, NotFound>) -> Result<T, Code> {
    result.map_err(|error| match error {
        NotFound::Member { code, .. } => code,
        NotFound::Fault(_) => "InternalError",
    })
}
pub fn check_output(flow: &Flow, declaration: &'static str, member: bool) -> Result<(), Fault> {
    if member {
        return Ok(());
    }
    let fault = Fault::invalid_output(declaration);
    flow.record_fault(fault.clone());
    Err(fault)
}
pub fn checked_read<T>(
    flow: &Flow,
    read: impl FnOnce() -> Result<T, Fault>,
) -> Result<T, NotFound> {
    if let Some(fault) = flow.first_fault() {
        return Err(fault.into());
    }
    read().map_err(|fault| {
        flow.record_fault(fault.clone());
        fault.into()
    })
}
pub fn query_value<T: Default>(flow: &Flow, result: Result<T, NotFound>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            if let NotFound::Fault(fault) = error {
                flow.record_fault(fault);
            }
            T::default()
        }
    }
}
pub fn value_hash(value: &impl ::std::hash::Hash) -> u64 {
    use ::std::hash::{DefaultHasher, Hasher};
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
pub fn ordered_hash(hashes: impl Iterator<Item = u64>) -> u64 {
    use ::std::hash::{DefaultHasher, Hasher};
    let mut hasher = DefaultHasher::new();
    for hash in hashes {
        hasher.write_u64(hash);
    }
    hasher.finish()
}
pub fn set_hash(hashes: impl Iterator<Item = u64>) -> u64 {
    let mut hashes: Vec<_> = hashes.collect();
    hashes.sort_unstable();
    hashes.dedup();
    value_hash(&hashes)
}
pub fn distinct_by<T>(
    items: Vec<T>,
    hash: impl Fn(&T) -> u64,
    equal: impl Fn(&T, &T) -> bool,
) -> Vec<T> {
    let mut seen = ::std::collections::HashMap::<u64, Vec<usize>>::new();
    let mut result = Vec::new();
    for item in items {
        let bucket = seen.entry(hash(&item)).or_default();
        if !bucket.iter().any(|&index| equal(&result[index], &item)) {
            bucket.push(result.len());
            result.push(item);
        }
    }
    result
}
pub fn call_result<T>(call: Call<T, Code>) -> Result<Result<T, Code>, Exit> {
    match call {
        Call::Done(output) => Ok(Ok(output)),
        Call::Refused(code) => Ok(Err(code)),
        Call::Aborted(code) => Err(Exit::Aborted(code)),
        Call::Faulted => Err(Exit::Faulted),
    }
}
pub fn same_hash_set<T: Eq + ::std::hash::Hash>(left: &[T], right: &[T]) -> bool {
    use ::std::collections::HashSet;
    left.iter().collect::<HashSet<_>>() == right.iter().collect::<HashSet<_>>()
}

/// Finishes an action, giving the first fault precedence over its refusal.
pub fn finish_action<T, R>(
    flow: &mut Flow<'static>,
    mark: crate::Mark,
    result: Result<T, R>,
    code: fn(R) -> Code,
) -> Call<T, Code> {
    if flow.faulted() {
        return Call::Faulted;
    }
    match result {
        Ok(value) => Call::Done(value),
        Err(refusal) => {
            flow.undo_to(mark);
            Call::Refused(code(refusal))
        }
    }
}

pub fn finish_infallible<T>(flow: &Flow, output: T) -> Call<T, Code> {
    if flow.faulted() {
        Call::Faulted
    } else {
        Call::Done(output)
    }
}

pub fn request_action<T>(call: Call<T, Code>) -> Result<T, Exit> {
    call_result(call)?.map_err(Exit::Aborted)
}

pub fn reaction_action<T>(
    flow: &mut Flow<'static>,
    action: &'static str,
    call: Call<T, Code>,
) -> Result<T, Exit> {
    call_result(call)?.map_err(|code| {
        flow.record_refusal(action, code);
        Exit::Faulted
    })
}

/// Attributes the writes made by sibling reactions in debug builds.
pub struct Siblings {
    #[cfg(debug_assertions)]
    writes: crate::SiblingWrites,
}

impl Siblings {
    pub fn new(_flow: &mut Flow<'static>) -> Self {
        #[cfg(debug_assertions)]
        _flow.watch_siblings();
        Self {
            #[cfg(debug_assertions)]
            writes: crate::SiblingWrites::default(),
        }
    }

    pub fn run(
        &mut self,
        flow: &mut Flow<'static>,
        name: &'static str,
        execute: impl FnOnce(&mut Flow<'static>) -> Result<(), Exit>,
    ) -> Result<(), Exit> {
        #[cfg(debug_assertions)]
        let mark = flow.savepoint();
        flow.in_reaction(name, execute)?;
        #[cfg(debug_assertions)]
        if !flow.check_siblings(&mut self.writes, mark, name) {
            return Err(Exit::Faulted);
        }
        Ok(())
    }
}

/// Former names supplied when opening an application.
#[derive(Default)]
pub struct Aliases<'a> {
    pub origins: &'a [OriginAlias<'a>],
    pub stored: &'a [crate::persistence::Alias<'a>],
}

/// Persistence and naming options for application startup.
#[derive(Default)]
pub struct StartOptions<'a> {
    pub journal: Option<Box<dyn crate::persistence::Journal>>,
    pub aliases: Aliases<'a>,
    pub migrations: Option<&'a crate::persistence::migration::Migrations<'a>>,
}

impl<'a> Aliases<'a> {
    pub fn stored_names(&self) -> Vec<crate::persistence::Alias<'a>> {
        let mut names = self.stored.to_vec();
        for alias in self.origins {
            if !names
                .iter()
                .any(|stored| stored.original == alias.original && stored.current == alias.current)
            {
                names.push(crate::persistence::Alias {
                    original: alias.original,
                    current: alias.current,
                });
            }
        }
        names
    }
}
