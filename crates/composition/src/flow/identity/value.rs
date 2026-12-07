use std::collections::BTreeMap;

use crate::checked::*;

use super::super::add_once;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Origin<'a> {
    pub input: &'a str,
    pub kind: &'a Identity,
    pub path: Vec<Part<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Part<'a> {
    Field(&'a str),
    Item,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Trace<'a> {
    pub origin: Origin<'a>,
    pub path: Vec<Part<'a>>,
    pub token: Token<'a>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Token<'a> {
    Input,
    Call(Site, Vec<Part<'a>>),
    Each(BindingId, Vec<Part<'a>>),
}

type Test<'a> = (Origin<'a>, Token<'a>);

#[derive(Clone, PartialEq, Eq)]
struct Membership<'a> {
    binding: BindingId,
    kind: &'a Identity,
    path: Vec<Part<'a>>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Value<'a> {
    pub traces: Vec<Trace<'a>>,
    pub members: Vec<(&'a Identity, Vec<Part<'a>>)>,
    when_present: Vec<Test<'a>>,
    members_when_present: Vec<Membership<'a>>,
}

impl<'a> Value<'a> {
    pub fn member(&self, kind: &Identity) -> bool {
        self.members
            .iter()
            .any(|(found, path)| *found == kind && path.is_empty())
    }

    pub fn join(&mut self, other: Self) {
        for trace in other.traces {
            add_once(&mut self.traces, &trace);
        }
        self.members.retain(|member| other.members.contains(member));
        self.when_present
            .retain(|test| other.when_present.contains(test));
        self.members_when_present
            .retain(|proof| other.members_when_present.contains(proof));
    }

    pub fn extend(&mut self, fields: Self) {
        for trace in fields.traces {
            add_once(&mut self.traces, &trace);
        }
        self.members.extend(fields.members);
    }

    pub fn forget_members(&mut self, writes: &[&str]) {
        self.members
            .retain(|(kind, _)| !writes.contains(&kind.instance.as_str()));
        self.members_when_present
            .retain(|proof| !writes.contains(&proof.kind.instance.as_str()));
    }
}

#[derive(Clone, Default)]
pub(super) struct Summary<'a> {
    pub tested: Vec<Origin<'a>>,
    pub excluded: Vec<Origin<'a>>,
    pub fields: Option<Vec<(&'a str, Value<'a>)>>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Scope<'a> {
    values: BTreeMap<usize, Value<'a>>,
    tested: Vec<Test<'a>>,
    excluded: Vec<Test<'a>>,
}

impl<'a> Scope<'a> {
    pub fn get(&self, id: BindingId) -> Value<'a> {
        self.values.get(&id.0).cloned().unwrap_or_default()
    }

    pub fn set(&mut self, id: BindingId, value: Value<'a>) {
        self.values.insert(id.0, value);
    }

    pub fn mark_member(&mut self, id: BindingId, path: Vec<Part<'a>>, identity: &'a Identity) {
        add_once(
            &mut self.values.entry(id.0).or_default().members,
            &(identity, path),
        );
    }

    pub fn record_test(&mut self, value: &[Trace<'a>], kind: &Identity) {
        for trace in matching(value, kind) {
            self.mark(trace);
        }
    }

    pub fn remember_presence(&self, selected: Self, value: &mut Value<'a>) {
        value.when_present = selected
            .tested
            .into_iter()
            .filter(|test| !self.tested.contains(test))
            .collect();
        for (id, selected) in selected.values {
            let binding = BindingId(id);
            let previous = self.get(binding);
            for (kind, path) in selected
                .members
                .into_iter()
                .filter(|member| !previous.members.contains(member))
            {
                value.members_when_present.push(Membership {
                    binding,
                    kind,
                    path,
                });
            }
        }
    }

    pub fn assume_present(&mut self, id: BindingId) {
        let value = self.get(id);
        for test in value.when_present {
            add_once(&mut self.tested, &test);
        }
        for proof in value.members_when_present {
            self.mark_member(proof.binding, proof.path, proof.kind);
        }
    }

    pub fn restrict_kind(&mut self, value: &[Trace<'a>], kind: &Identity, holds: bool) {
        for trace in value {
            if (trace.origin.kind == kind) != holds {
                for excluded in matching(value, trace.origin.kind) {
                    add_once(&mut self.excluded, &test(excluded));
                }
            }
        }
    }

    pub fn excluded(&self, trace: &Trace<'a>) -> bool {
        self.excluded.contains(&test(trace))
    }

    pub fn summary(self) -> Summary<'a> {
        Summary {
            tested: input_origins(self.tested),
            excluded: input_origins(self.excluded),
            fields: None,
        }
    }

    pub fn tested(&self, trace: &Trace<'a>) -> bool {
        self.tested.contains(&test(trace))
            || self.tested.contains(&(trace.origin.clone(), Token::Input))
    }

    pub fn mark(&mut self, trace: &Trace<'a>) {
        add_once(&mut self.tested, &test(trace));
    }

    pub fn write(&mut self, instance: &str) {
        for value in self.values.values_mut() {
            value.forget_members(&[instance]);
        }
    }

    pub fn clear_members(&mut self) {
        for value in self.values.values_mut() {
            value.members.clear();
            value.members_when_present.clear();
        }
    }

    pub fn with_tests(&self) -> Self {
        Self {
            values: BTreeMap::new(),
            tested: self.tested.clone(),
            excluded: self.excluded.clone(),
        }
    }

    pub fn join(&mut self, mut additional: Self) {
        for (id, current) in &mut self.values {
            current.join(additional.values.remove(id).unwrap_or_default());
        }
        for (id, mut value) in additional.values {
            value.members.clear();
            value.members_when_present.clear();
            value.when_present.clear();
            self.values.insert(id, value);
        }
        // An alternative that excludes a kind need not test that kind.
        self.tested
            .retain(|test| additional.tested.contains(test) || additional.excluded.contains(test));
        for test in additional.tested {
            if self.excluded.contains(&test) {
                add_once(&mut self.tested, &test);
            }
        }
        self.excluded
            .retain(|test| additional.excluded.contains(test));
    }
}

fn input_origins(tests: Vec<Test<'_>>) -> Vec<Origin<'_>> {
    tests
        .into_iter()
        .filter_map(|(origin, token)| (token == Token::Input).then_some(origin))
        .collect()
}

fn test<'a>(trace: &Trace<'a>) -> Test<'a> {
    (trace.origin.clone(), trace.token.clone())
}

fn matching<'a, 'v>(value: &'v [Trace<'a>], kind: &Identity) -> Vec<&'v Trace<'a>> {
    let mut matching = value
        .iter()
        .filter(|trace| trace.path.is_empty() && trace.origin.kind == kind);
    let Some(first) = matching.next() else {
        return Vec::new();
    };
    if first.token == Token::Input && first.origin.path.contains(&Part::Item) {
        return Vec::new();
    }
    let mut found = vec![first];
    for trace in matching {
        if first.token == Token::Input || trace.token != first.token {
            return Vec::new();
        }
        found.push(trace);
    }
    found
}

pub(super) fn input<'a>(types: &'a [Type], name: &'a str, ty: TypeId) -> Value<'a> {
    Value {
        traces: leaves(types, ty)
            .into_iter()
            .map(|(kind, path)| Trace {
                origin: Origin {
                    input: name,
                    kind,
                    path: path.clone(),
                },
                path,
                token: Token::Input,
            })
            .collect(),
        ..Value::default()
    }
}

pub(super) fn project<'a>(mut value: Value<'a>, part: &Part<'_>) -> Value<'a> {
    value
        .traces
        .retain_mut(|trace| project_path(&mut trace.path, part));
    value
        .members
        .retain_mut(|(_, path)| project_path(path, part));
    value
}

fn project_path(path: &mut Vec<Part<'_>>, part: &Part<'_>) -> bool {
    if path.first() != Some(part) {
        return false;
    }
    path.remove(0);
    true
}

pub(super) fn wrap<'a>(mut value: Value<'a>, part: Part<'a>) -> Value<'a> {
    for trace in &mut value.traces {
        trace.path.insert(0, part.clone());
    }
    for (_, path) in &mut value.members {
        path.insert(0, part.clone());
    }
    value
}

pub(super) fn leaves<'a>(types: &'a [Type], ty: TypeId) -> Vec<(&'a Identity, Vec<Part<'a>>)> {
    let mut pending = vec![(ty, Vec::new())];
    let mut leaves = Vec::new();
    while let Some((ty, path)) = pending.pop() {
        match &types[ty.0] {
            Type::Identity(kinds) => leaves.extend(kinds.iter().map(|kind| (kind, path.clone()))),
            Type::Row { fields, .. } => pending.extend(fields.iter().rev().map(|field| {
                let mut path = path.clone();
                path.push(Part::Field(&field.name));
                (field.value.ty, path)
            })),
            Type::List { element, .. } => {
                let mut path = path;
                path.push(Part::Item);
                pending.push((element.ty, path));
            }
            _ => {}
        }
    }
    leaves
}
