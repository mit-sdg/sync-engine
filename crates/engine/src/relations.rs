//! Membership, reverse-reference and unique indexes derived from generated rows.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::{
    Fault, FaultKind, Flow, Key, KeyPart, Promise, Ref, RowRef, Store, flow::Slot, row_ref::Root,
};

type Membership = (Key, Ref);
type UniqueKey = (Key, Option<RowRef>, Vec<KeyPart>);

#[derive(Clone)]
struct Edge {
    declaration: &'static str,
    source: RowRef,
    kind: Reference,
}

type Referrer = (&'static str, Root, Reference);

impl Edge {
    fn referrer(&self) -> Referrer {
        (self.declaration, self.source.root, self.kind)
    }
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

/// The index facts contributed by a row and its pairs.
pub struct Facts {
    source: RowRef,
    owner: Option<RowRef>,
    present: Vec<Membership>,
    references: Vec<(Membership, Edge)>,
    unique: Vec<(UniqueKey, RowRef)>,
    missing: Option<Fault>,
}

impl Facts {
    pub(crate) fn new(source: RowRef) -> Self {
        Self {
            source,
            owner: None,
            present: vec![],
            references: vec![],
            unique: vec![],
            missing: None,
        }
    }

    pub fn member_of(&mut self, key: Key) {
        if let Some(id) = self.source.id() {
            self.present.push((key, id));
        }
    }

    pub fn parent_member(&mut self, key: Key, declaration: &'static str) {
        if let Some(id) = self.source.id() {
            self.set_member(key, id, declaration);
        }
    }

    pub fn set_member(&mut self, key: Key, id: Ref, declaration: &'static str) {
        self.reference(key, id, declaration, Reference::Set);
    }

    pub fn subset_member(&mut self, key: Key, id: Ref, declaration: &'static str) {
        self.reference(key, id, declaration, Reference::Subset);
    }

    pub fn containment(&mut self, key: Key, declaration: &'static str) {
        if let Some(id) = self.source.id() {
            self.containment_of(key, id, declaration);
        }
    }

    pub fn containment_of(&mut self, key: Key, id: Ref, declaration: &'static str) {
        self.reference(key, id, declaration, Reference::Containment);
    }

    fn reference(&mut self, key: Key, id: Ref, declaration: &'static str, kind: Reference) {
        self.references.push((
            (key, id),
            Edge {
                declaration,
                source: self.source.clone(),
                kind,
            },
        ));
    }

    pub fn unique<T: Clone + Eq + std::hash::Hash + std::fmt::Debug + 'static>(
        &mut self,
        key: Key,
        value: &T,
    ) {
        self.unique_parts(key, vec![KeyPart::new(value)]);
    }

    pub fn unique_parts(&mut self, key: Key, parts: Vec<KeyPart>) {
        self.unique
            .push(((key, self.owner.clone(), parts), self.source.clone()));
    }

    pub fn pairs<K: Clone + Eq + std::hash::Hash + std::fmt::Debug + 'static, V>(
        &mut self,
        key: Key,
        pairs: &crate::Pairs<K, V>,
        mut collect: impl FnMut(&mut Facts, &K, &V),
    ) {
        let parent = self.source.clone();
        let owner = self.owner.replace(parent.clone());
        for (element, row) in pairs.iter() {
            self.source = parent.clone().pair(key, KeyPart::new(element));
            collect(self, element, row);
        }
        self.source = parent;
        self.owner = owner;
    }

    pub(crate) fn missing(&mut self, key: Key, member: RowRef) {
        self.missing = Some(broken(Promise::Required, key.declaration(), vec![member]));
    }
}

#[derive(Default)]
struct Graph {
    declarations: &'static [Key],
    rows: BTreeMap<Root, Facts>,
    members: BTreeMap<Key, BTreeSet<Ref>>,
    reverse: BTreeMap<Membership, BTreeMap<Referrer, Edge>>,
    unique: HashMap<UniqueKey, Vec<RowRef>>,
}

impl Graph {
    fn replace(&mut self, next: Facts) -> Facts {
        let root = next.source.root;
        let previous = self
            .rows
            .remove(&root)
            .unwrap_or_else(|| Facts::new(next.source.clone()));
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
                edges.remove(&edge.referrer());
                if edges.is_empty() {
                    self.reverse.remove(target);
                }
            }
        }
        for (key, member) in &previous.unique {
            if let Some(members) = self.unique.get_mut(key) {
                members.retain(|entry| entry != member);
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
                .entry(edge.referrer())
                .or_insert_with(|| edge.clone());
        }
        for (key, member) in &next.unique {
            self.unique
                .entry(key.clone())
                .or_default()
                .push(member.clone());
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
            vec![edge.source.clone(), RowRef::row(scope, id)],
        ))
    }
}

#[derive(Default)]
pub(crate) struct Touched {
    rows: BTreeSet<Root>,
    memberships: BTreeSet<Membership>,
}

#[derive(Clone, Copy)]
pub struct Relations(Slot<Graph>);

impl Relations {
    pub fn new(store: &mut Store, declarations: &'static [Key]) -> Self {
        store.require_startup();
        Self(store.slot(Graph {
            declarations,
            ..Graph::default()
        }))
    }

    pub fn check_store(self, flow: &mut Flow, concept: &'static str) -> Result<(), Fault> {
        if flow.slot(self.0).is_some() {
            Ok(())
        } else {
            Err(flow.fault(Fault::new(FaultKind::WrongStore, concept, vec![])))
        }
    }

    pub fn members<'a>(self, flow: &'a Flow, scope: Key) -> impl Iterator<Item = Ref> + use<'a> {
        flow.slot(self.0)
            .and_then(|graph| graph.members.get(&scope))
            .into_iter()
            .flatten()
            .copied()
    }

    pub(crate) fn replace(self, flow: &mut Flow, facts: Facts) {
        let root = facts.source.root;
        let Some(graph) = flow.slot_mut(self.0) else {
            return;
        };
        let previous = graph.replace(facts);
        let touched = flow.touched(self.0.index, self);
        touched.memberships.extend(previous.present.iter().copied());
        touched.rows.insert(root);
        flow.undo(move |store| {
            if let Some(graph) = store.get_mut(self.0) {
                graph.replace(previous);
            }
        });
    }

    pub fn find_pair<T: Clone + 'static>(
        self,
        flow: &mut Flow,
        key: Key,
        owner: RowRef,
        parts: Vec<KeyPart>,
    ) -> Option<T> {
        self.find(flow, key, Some(owner), parts)?.element()
    }

    pub(crate) fn find(
        self,
        flow: &mut Flow,
        scope: Key,
        owner: Option<RowRef>,
        key: Vec<KeyPart>,
    ) -> Option<RowRef> {
        let members = flow.slot(self.0)?.unique.get(&(scope, owner, key))?;
        let first = members.iter().min_by_key(|member| member.root)?.clone();
        if let Some(second) = members
            .iter()
            .filter(|&member| *member != first)
            .min_by_key(|member| member.root)
        {
            flow.fault(Fault::new(
                FaultKind::AmbiguousLookup,
                scope.declaration(),
                vec![first.clone(), second.clone()],
            ));
        }
        Some(first)
    }

    pub(crate) fn check(self, flow: &Flow, touched: &Touched) -> Result<(), Fault> {
        let Some(graph) = flow.slot(self.0) else {
            return Ok(());
        };
        let rank = |key| {
            graph
                .declarations
                .iter()
                .position(|&declared| declared == key)
        };
        let mut roots: Vec<_> = touched.rows.iter().collect();
        roots.sort_by_key(|root| (root.id.is_none(), rank(root.key), root.id));
        for root in roots {
            let Some(facts) = graph.rows.get(root) else {
                continue;
            };
            if let Some(missing) = &facts.missing {
                return Err(missing.clone());
            }
            for (target, edge) in &facts.references {
                graph.check_reference(*target, edge)?;
            }
            for (key, member) in &facts.unique {
                if let Some(other) = graph
                    .unique
                    .get(key)
                    .into_iter()
                    .flatten()
                    .filter(|other| *other != member)
                    .min_by_key(|other| other.root)
                {
                    return Err(broken(
                        Promise::Unique,
                        key.0.declaration(),
                        vec![member.clone(), other.clone()],
                    ));
                }
            }
        }
        let mut memberships: Vec<_> = touched.memberships.iter().collect();
        memberships.sort_by_key(|(key, id)| (rank(*key), *id));
        for target in memberships {
            if !graph
                .members
                .get(&target.0)
                .is_some_and(|ids| ids.contains(&target.1))
                && let Some(edge) = graph
                    .reverse
                    .get(target)
                    .and_then(|edges| edges.values().next())
            {
                graph.check_reference(*target, edge)?;
            }
        }
        Ok(())
    }
}

fn broken(promise: Promise, declaration: &'static str, members: Vec<RowRef>) -> Fault {
    Fault::new(FaultKind::Promise(promise), declaration, members)
}
