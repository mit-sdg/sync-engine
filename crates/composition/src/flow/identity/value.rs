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

pub(super) type Value<'a> = Vec<Trace<'a>>;

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Scope<'a> {
    values: BTreeMap<usize, Value<'a>>,
    tested: Vec<Test<'a>>,
}

impl<'a> Scope<'a> {
    pub fn get(&self, id: BindingId) -> Value<'a> {
        self.values.get(&id.0).cloned().unwrap_or_default()
    }

    pub fn set(&mut self, id: BindingId, value: Value<'a>) {
        self.values.insert(id.0, value);
    }

    pub fn record_test(&mut self, value: &[Trace<'a>], kind: &Identity) {
        let mut matching = value
            .iter()
            .filter(|trace| trace.path.is_empty() && trace.origin.kind == kind);
        if let Some(trace) = matching.next()
            && (trace.token != Token::Input || !trace.origin.path.contains(&Part::Item))
        {
            let mut tested = vec![trace];
            for other in matching {
                if trace.token == Token::Input || other.token != trace.token {
                    return;
                }
                tested.push(other);
            }
            for trace in tested {
                self.mark(trace);
            }
        }
    }

    pub fn tested(&self, trace: &Trace<'a>) -> bool {
        self.tested
            .contains(&(trace.origin.clone(), trace.token.clone()))
            || self.tested.contains(&(trace.origin.clone(), Token::Input))
    }

    pub fn mark(&mut self, trace: &Trace<'a>) {
        add_once(
            &mut self.tested,
            &(trace.origin.clone(), trace.token.clone()),
        );
    }

    pub fn with_tests(&self) -> Self {
        Self {
            values: BTreeMap::new(),
            tested: self.tested.clone(),
        }
    }

    pub fn join(&mut self, additional: Self) {
        for (id, values) in additional.values {
            let joined = self.values.entry(id).or_default();
            for value in values {
                add_once(joined, &value);
            }
        }
        self.tested.retain(|test| additional.tested.contains(test));
    }
}

pub(super) fn project<'a>(value: Value<'a>, part: &Part<'_>) -> Value<'a> {
    value
        .into_iter()
        .filter_map(|mut trace| {
            if trace.path.first() != Some(part) {
                return None;
            }
            trace.path.remove(0);
            Some(trace)
        })
        .collect()
}

pub(super) fn wrap<'a>(value: Value<'a>, part: Part<'a>) -> Value<'a> {
    value
        .into_iter()
        .map(|mut trace| {
            trace.path.insert(0, part.clone());
            trace
        })
        .collect()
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
