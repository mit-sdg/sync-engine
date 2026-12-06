//! Membership, reverse-reference and unique indexes derived from generated rows.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::{Fault, FaultKind, Flow, KeyPart, Promise, Ref, Scope, Store, Subject, flow::Slot};

type Membership = (Scope, Ref);
type UniqueKey = (Scope, Option<Subject>, Vec<KeyPart>);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    declaration: &'static str,
    source: Subject,
    kind: Reference,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reference {
    Set,
    Subset,
    Containment,
}

impl Reference {
    fn promise(self) -> Promise {
        match self {
            Self::Set => Promise::SetMember,
            Self::Subset => Promise::SubsetMember,
            Self::Containment => Promise::Containment,
        }
    }
}

#[derive(Default)]
pub struct Facts {
    present: Vec<Membership>,
    references: Vec<(Membership, Edge)>,
    unique: Vec<(UniqueKey, &'static str, Subject)>,
    missing: Option<Fault>,
}

impl Facts {
    pub fn present(&mut self, scope: Scope, id: Ref) {
        self.present.push((scope, id));
    }

    pub fn set_member(
        &mut self,
        scope: Scope,
        id: Ref,
        declaration: &'static str,
        source: &Subject,
    ) {
        self.reference(scope, id, declaration, source, Reference::Set);
    }

    pub fn subset_member(
        &mut self,
        scope: Scope,
        id: Ref,
        declaration: &'static str,
        source: &Subject,
    ) {
        self.reference(scope, id, declaration, source, Reference::Subset);
    }

    pub fn containment(
        &mut self,
        scope: Scope,
        id: Ref,
        declaration: &'static str,
        source: &Subject,
    ) {
        self.reference(scope, id, declaration, source, Reference::Containment);
    }

    fn reference(
        &mut self,
        scope: Scope,
        id: Ref,
        declaration: &'static str,
        source: &Subject,
        kind: Reference,
    ) {
        self.references.push((
            (scope, id),
            Edge {
                declaration,
                source: source.clone(),
                kind,
            },
        ));
    }

    pub fn unique(
        &mut self,
        scope: Scope,
        owner: Option<Subject>,
        key: Vec<KeyPart>,
        declaration: &'static str,
        member: &Subject,
    ) {
        self.unique
            .push(((scope, owner, key), declaration, member.clone()));
    }

    pub fn missing(&mut self, declaration: &'static str, member: &Subject) {
        self.missing = Some(broken(Promise::Required, declaration, vec![member.clone()]));
    }
}

#[derive(Default)]
struct Graph {
    rows: BTreeMap<Subject, Facts>,
    members: BTreeMap<Scope, BTreeSet<Ref>>,
    reverse: BTreeMap<Membership, BTreeSet<Edge>>,
    unique: HashMap<UniqueKey, BTreeSet<Subject>>,
}

impl Graph {
    fn replace(&mut self, root: Subject, next: Facts) -> Facts {
        let previous = self.rows.remove(&root).unwrap_or_default();
        for (scope, id) in &previous.present {
            if let Some(ids) = self.members.get_mut(scope) {
                ids.remove(id);
                if ids.is_empty() {
                    self.members.remove(scope);
                }
            }
        }
        for (target, edge) in &previous.references {
            if let Some(edges) = self.reverse.get_mut(target) {
                edges.remove(edge);
                if edges.is_empty() {
                    self.reverse.remove(target);
                }
            }
        }
        for (key, _, member) in &previous.unique {
            if let Some(members) = self.unique.get_mut(key) {
                members.remove(member);
                if members.is_empty() {
                    self.unique.remove(key);
                }
            }
        }
        for &(scope, id) in &next.present {
            self.members.entry(scope).or_default().insert(id);
        }
        for (target, edge) in &next.references {
            self.reverse
                .entry(*target)
                .or_default()
                .insert(edge.clone());
        }
        for (key, _, member) in &next.unique {
            self.unique
                .entry(key.clone())
                .or_default()
                .insert(member.clone());
        }
        if !next.present.is_empty()
            || !next.references.is_empty()
            || !next.unique.is_empty()
            || next.missing.is_some()
        {
            self.rows.insert(root, next);
        }
        previous
    }

    fn check_reference(&self, (scope, id): Membership, edge: &Edge) -> Result<(), Fault> {
        if self
            .members
            .get(&scope)
            .is_some_and(|ids| ids.contains(&id))
        {
            return Ok(());
        }
        Err(broken(
            edge.kind.promise(),
            edge.declaration,
            vec![edge.source.clone(), Subject::member(id)],
        ))
    }
}

#[derive(Default)]
pub(crate) struct Touched {
    rows: BTreeSet<Subject>,
    memberships: BTreeSet<Membership>,
}

#[derive(Clone, Copy)]
pub struct Relations(Slot<Graph>);

impl Relations {
    pub fn new(store: &mut Store) -> Self {
        Self(store.slot(Graph::default()))
    }

    pub fn belongs_to(self, flow: &Flow<'_>) -> bool {
        flow.slot(self.0).is_some()
    }

    pub fn members<'a>(
        self,
        flow: &'a Flow<'_>,
        scope: Scope,
    ) -> impl Iterator<Item = Ref> + use<'a> {
        flow.slot(self.0)
            .and_then(|graph| graph.members.get(&scope))
            .into_iter()
            .flatten()
            .copied()
    }

    pub fn replace(self, flow: &mut Flow<'_>, root: Subject, facts: Facts) {
        let Some(graph) = flow.slot_mut(self.0) else {
            flow.fault(Fault::new(FaultKind::WrongStore, "relations", vec![]));
            return;
        };
        let previous = graph.replace(root.clone(), facts);
        let touched = flow.touched(self.0.index, self);
        touched.memberships.extend(previous.present.iter().copied());
        touched.rows.insert(root.clone());
        flow.undo(move |store| {
            if let Some(graph) = store.get_mut(self.0) {
                graph.replace(root, previous);
            }
        });
    }

    pub fn find(
        self,
        flow: &mut Flow<'_>,
        scope: Scope,
        owner: Option<Subject>,
        key: Vec<KeyPart>,
        declaration: &'static str,
    ) -> Option<Subject> {
        let mut members = flow.slot(self.0)?.unique.get(&(scope, owner, key))?.iter();
        let first = members.next()?.clone();
        if let Some(second) = members.next() {
            flow.fault(Fault::new(
                FaultKind::AmbiguousLookup,
                declaration,
                vec![first.clone(), second.clone()],
            ));
        }
        Some(first)
    }

    pub(crate) fn check(self, flow: &Flow<'_>, touched: &Touched) -> Result<(), Fault> {
        let Some(graph) = flow.slot(self.0) else {
            return Ok(());
        };
        for root in &touched.rows {
            let Some(facts) = graph.rows.get(root) else {
                continue;
            };
            if let Some(missing) = &facts.missing {
                return Err(missing.clone());
            }
            for (target, edge) in &facts.references {
                graph.check_reference(*target, edge)?;
            }
            for (key, declaration, member) in &facts.unique {
                if let Some(other) = graph
                    .unique
                    .get(key)
                    .into_iter()
                    .flatten()
                    .find(|other| *other != member)
                {
                    return Err(broken(
                        Promise::Unique,
                        declaration,
                        vec![member.clone(), other.clone()],
                    ));
                }
            }
        }
        for target in &touched.memberships {
            if !graph
                .members
                .get(&target.0)
                .is_some_and(|ids| ids.contains(&target.1))
                && let Some(edge) = graph.reverse.get(target).and_then(|edges| edges.first())
            {
                graph.check_reference(*target, edge)?;
            }
        }
        Ok(())
    }
}

fn broken(promise: Promise, declaration: &'static str, members: Vec<Subject>) -> Fault {
    Fault::new(FaultKind::Promise(promise), declaration, members)
}
