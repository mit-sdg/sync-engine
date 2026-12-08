use crate::{Fault, FaultKind, Flow, Key, Ref, Relations, savepoint::Mark, wire::Value};

/// The writes made by the completed siblings of one trigger.
#[derive(Default)]
pub struct SiblingWrites(Vec<(Write, &'static str)>);

#[derive(Clone, PartialEq, Eq)]
struct Target {
    relation: usize,
    key: Key,
    row: Option<Ref>,
    path: Vec<String>,
    element: Option<Value>,
}

#[derive(Clone)]
pub(crate) struct Write(Target, Option<Value>);

impl Flow<'static> {
    /// Enables write attribution for this flow.
    pub fn watch_siblings(&mut self) {
        self.watch_writes = true;
    }

    /// Attributes the surviving writes since the mark to this sibling.
    pub fn check_siblings(
        &mut self,
        siblings: &mut SiblingWrites,
        start: Mark,
        name: &'static str,
    ) -> bool {
        let writes = self.journal.writes_since(self.slots.namespace, start);
        for current in &writes {
            if let Some((_, other)) = siblings
                .0
                .iter()
                .find(|(prior, _)| prior.0 == current.0 && prior.1 != current.1)
            {
                let target = &current.0;
                let member = target.row.map_or_else(
                    || crate::RowRef::singleton(target.key),
                    |row| crate::RowRef::row(target.key, row),
                );
                let mut fault = Fault::new(
                    FaultKind::SiblingWrite,
                    target.key.declaration(),
                    vec![member],
                );
                fault.dispatch = Some(crate::DispatchTrace {
                    action: target.key.declaration(),
                    code: "SiblingWrite",
                    reaction_path: vec![other, name],
                });
                self.fault(fault);
                return false;
            }
        }
        siblings
            .0
            .extend(writes.into_iter().map(|write| (write, name)));
        true
    }

    pub(crate) fn set_field(
        &mut self,
        relations: Relations,
        key: Key,
        row: Ref,
        field: &'static str,
        value: Value,
    ) {
        let target = Target {
            relation: relations.index(),
            key,
            row: Some(row),
            path: vec![field.into()],
            element: None,
        };
        self.journal.note(Write(target, Some(value)));
    }

    pub(crate) fn assign_row(
        &mut self,
        relations: Relations,
        key: Key,
        row: Option<Ref>,
        value: &(Value, &'static [&'static str]),
    ) {
        if let Value::Object(fields) = &value.0 {
            for (name, value_to_write) in fields {
                if value.1.contains(&name.as_str()) {
                    continue;
                }
                let target = Target {
                    relation: relations.index(),
                    key,
                    row,
                    path: vec![name.clone()],
                    element: None,
                };
                self.journal
                    .note(Write(target, Some(value_to_write.clone())));
            }
        }
    }

    pub(crate) fn row_writes(
        &mut self,
        relations: Relations,
        key: Key,
        row: Option<Ref>,
        before: Option<(Value, &'static [&'static str])>,
        after: Option<(Value, &'static [&'static str])>,
    ) {
        let mut target = Target {
            relation: relations.index(),
            key,
            row,
            path: Vec::new(),
            element: None,
        };
        if before.is_some() != after.is_some() {
            self.journal.note(Write(
                target.clone(),
                after.as_ref().map(|_| Value::Bool(true)),
            ));
        }
        let sets = after
            .as_ref()
            .or(before.as_ref())
            .map_or(&[][..], |(_, sets)| *sets);
        changes(
            self,
            &mut target,
            before.as_ref().map(|(value, _)| value),
            after.as_ref().map(|(value, _)| value),
            sets,
        );
    }
}

fn changes(
    flow: &mut Flow<'static>,
    target: &mut Target,
    before: Option<&Value>,
    after: Option<&Value>,
    sets: &[&str],
) {
    if before == after {
        return;
    }
    if target
        .path
        .last()
        .is_some_and(|field| sets.contains(&field.as_str()))
        && let (Some(before), Some(after)) = (set_elements(before), set_elements(after))
    {
        for (source, other, added) in [(before, after, false), (after, before, true)] {
            for value in source.iter().filter(|value| !other.contains(value)) {
                target.element = Some(value.clone());
                flow.journal
                    .note(Write(target.clone(), Some(Value::Bool(added))));
            }
        }
        target.element = None;
        return;
    }
    match (before, after) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            for (key, value) in b {
                target.path.push(key.clone());
                changes(
                    flow,
                    target,
                    a.iter()
                        .find(|(name, _)| name == key)
                        .map(|(_, value)| value),
                    Some(value),
                    sets,
                );
                target.path.pop();
            }
            for (key, value) in a {
                if !b.iter().any(|(name, _)| name == key) {
                    target.path.push(key.clone());
                    changes(flow, target, Some(value), None, sets);
                    target.path.pop();
                }
            }
        }
        (None, Some(Value::Object(fields))) | (Some(Value::Object(fields)), None) => {
            for (key, value) in fields {
                target.path.push(key.clone());
                changes(
                    flow,
                    target,
                    before.is_some().then_some(value),
                    after.is_some().then_some(value),
                    sets,
                );
                target.path.pop();
            }
        }
        _ if !target.path.is_empty() => flow.journal.note(Write(target.clone(), after.cloned())),
        _ => {}
    }
}

fn set_elements(value: Option<&Value>) -> Option<&[Value]> {
    match value {
        Some(Value::List(items)) => Some(items),
        None => Some(&[]),
        _ => None,
    }
}

pub(crate) struct Observe<T> {
    encode: fn(&T) -> Value,
    sets: &'static [&'static str],
}

impl<T> Copy for Observe<T> {}
impl<T> Clone for Observe<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Observe<T> {
    pub(crate) fn new(encode: fn(&T) -> Value, sets: &'static [&'static str]) -> Self {
        Self { encode, sets }
    }

    pub(crate) fn row(observer: Option<Self>, row: &T) -> (Value, &'static [&'static str]) {
        observer.map_or((Value::Null, &[]), |observe| {
            ((observe.encode)(row), observe.sets)
        })
    }
}
