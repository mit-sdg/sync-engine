//! Membership, reverse-reference and unique indexes derived from generated rows.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::{
    Fault, FaultKind, Flow, Key, KeyPart, Promise, Ref, RowRef, Store,
    flow::Slot,
    persistence::JournalLocation,
    row_ref::Root,
    sequence::{MatchOrder, Order},
};

type Membership = (Key, Ref);
type Target = (Option<Key>, Ref);
type UniqueKey = (Key, Option<RowRef>, Vec<KeyPart>);

#[derive(Clone)]
struct Edge {
    declaration: &'static str,
    source: RowRef,
    slot: usize,
    promise: Option<Promise>,
}

type Referrer = (&'static str, Option<Root>, Option<Promise>);

impl Edge {
    fn referrer(&self) -> Referrer {
        (self.declaration, Some(self.source.root), self.promise)
    }
}

#[derive(Clone, PartialEq, Eq)]
struct UniqueMember {
    row: RowRef,
    slot: usize,
}

/// The index facts contributed by a row and its pairs.
pub struct Facts {
    source: RowRef,
    pub(crate) slot: usize,
    owner: Option<RowRef>,
    present: Vec<Membership>,
    references: Vec<(Target, Edge)>,
    unique: Vec<(UniqueKey, UniqueMember)>,
    missing: Option<(usize, Fault)>,
}

impl Facts {
    pub(crate) fn new(source: RowRef, slot: usize) -> Self {
        Self {
            source,
            slot,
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

    pub fn set_member(&mut self, key: Key, id: Ref, declaration: &'static str) {
        self.reference(key, id, declaration, Promise::SetMember);
    }

    pub fn subset_member(&mut self, key: Key, id: Ref, declaration: &'static str) {
        self.reference(key, id, declaration, Promise::SubsetMember);
    }

    pub fn outside_reference(&mut self, id: Ref, declaration: &'static str) {
        self.edge((None, id), declaration, None);
    }

    fn reference(&mut self, key: Key, id: Ref, declaration: &'static str, promise: Promise) {
        self.edge((Some(key), id), declaration, Some(promise));
    }

    fn edge(&mut self, target: Target, declaration: &'static str, promise: Option<Promise>) {
        self.references.push((
            target,
            Edge {
                declaration,
                source: self.source.clone(),
                slot: self.slot,
                promise,
            },
        ));
    }

    pub fn unique<T: Clone + Eq + std::hash::Hash + std::fmt::Debug + Send + Sync + 'static>(
        &mut self,
        key: Key,
        value: &T,
    ) {
        self.unique_parts(key, vec![KeyPart::new(value)]);
    }

    pub fn unique_parts(&mut self, key: Key, parts: Vec<KeyPart>) {
        self.unique.push((
            (key, self.owner.clone(), parts),
            UniqueMember {
                row: self.source.clone(),
                slot: self.slot,
            },
        ));
    }

    pub fn pairs<K: Clone + Eq + std::hash::Hash + std::fmt::Debug + Send + Sync + 'static, V>(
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
        self.missing = Some((
            self.slot,
            broken(Promise::Required, key.declaration(), vec![member]),
        ));
    }
}

#[derive(Default)]
struct Graph {
    declarations: &'static [Key],
    rows: BTreeMap<Root, Facts>,
    members: BTreeMap<Key, BTreeSet<Ref>>,
    orders: BTreeMap<Key, Order>,
    reverse: BTreeMap<(Target, Referrer), Edge>,
    unique: HashMap<UniqueKey, Vec<UniqueMember>>,
}

impl Graph {
    fn rank(&self, key: Key) -> Option<usize> {
        self.declarations
            .iter()
            .position(|&declared| declared == key)
    }

    fn order(&self, root: &Root) -> (bool, Option<usize>, Option<Ref>) {
        (root.id.is_none(), self.rank(root.key), root.id)
    }

    fn replace(&mut self, next: Facts) -> Facts {
        let root = next.source.root;
        let previous = self
            .rows
            .remove(&root)
            .unwrap_or_else(|| Facts::new(next.source.clone(), next.slot));
        for (scope, id) in &previous.present {
            if let Some(ids) = self.members.get_mut(scope) {
                ids.remove(id);
                if ids.is_empty() {
                    self.members.remove(scope);
                }
            }
        }
        for (target, edge) in &previous.references {
            self.reverse.remove(&(*target, edge.referrer()));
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
                .entry((*target, edge.referrer()))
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

    fn first_reference(&self, target: Membership) -> Option<&Edge> {
        let target = (Some(target.0), target.1);
        let ((found, _), edge) = self.reverse.range((target, ("", None, None))..).next()?;
        (*found == target).then_some(edge)
    }

    fn check_reference(&self, (scope, id): Membership, edge: &Edge) -> Result<(), Fault> {
        let Some(promise) = edge.promise else {
            return Ok(());
        };
        if self
            .members
            .get(&scope)
            .is_some_and(|ids| ids.contains(&id))
        {
            return Ok(());
        }
        Err(broken(
            promise,
            edge.declaration,
            vec![edge.source.clone(), RowRef::row(scope, id)],
        ))
    }
}

#[derive(Clone, Default)]
pub(crate) struct Touched {
    rows: BTreeSet<Root>,
    memberships: BTreeSet<Membership>,
}

#[derive(Clone, Copy)]
pub struct Relations(Slot<Graph>);

impl Relations {
    pub fn new(store: &mut Store, declarations: &'static [Key]) -> Self {
        let relations = Self(store.slot(Graph {
            declarations,
            ..Graph::default()
        }));
        store.register_relations(relations);
        relations
    }

    pub(crate) fn index(self) -> usize {
        self.0.index
    }

    /// Whether this instance has a surviving write in the marked range.
    #[cfg(debug_assertions)]
    pub fn wrote_between(self, flow: &Flow, start: crate::Mark, end: crate::Mark) -> bool {
        flow.wrote_between(start, end, self.0)
    }

    pub fn check_store(self, flow: &mut Flow<'static>, concept: &'static str) -> Result<(), Fault> {
        self.check_read(flow, concept)
            .inspect_err(|fault| flow.fault(fault.clone()))
    }

    pub fn check_read(self, flow: &Flow, concept: &'static str) -> Result<(), Fault> {
        flow.slot(self.0)
            .map(|_| ())
            .ok_or_else(|| Fault::at(FaultKind::WrongStore, concept))
    }

    pub(crate) fn register_order(self, store: &mut Store, scope: Key, order: Order) {
        if let Some(graph) = store.get_mut(self.0) {
            graph.orders.insert(scope, order);
        }
    }

    /// Gives a stage its sequence's order.
    pub fn order_stage(self, store: &mut Store, stage: Key, sequence: Key) {
        if let Some(graph) = store.get_mut(self.0)
            && let Some(&order) = graph.orders.get(&sequence)
        {
            graph.orders.insert(stage, order);
        }
    }

    pub(crate) fn members<'a>(
        self,
        flow: &'a Flow<'_>,
        scope: Key,
    ) -> impl Iterator<Item = Ref> + use<'a> {
        let graph = flow.slot(self.0);
        let matches = graph
            .and_then(|graph| graph.members.get(&scope))
            .into_iter()
            .flatten()
            .copied();
        let order = graph.and_then(|graph| graph.orders.get(&scope));
        self.lookup_order(flow, order, matches, MatchOrder::Identity)
    }

    pub(crate) fn by_field<'a>(
        self,
        flow: &'a Flow<'_>,
        scope: Key,
        target_set: Option<Key>,
        declaration: &'static str,
        id: Ref,
    ) -> impl Iterator<Item = Ref> + use<'a> {
        let target = (target_set, id);
        let graph = flow.slot(self.0);
        let matches = graph
            .into_iter()
            .flat_map(move |graph| graph.reverse.range((target, (declaration, None, None))..))
            .take_while(move |((found, (field, ..)), _)| *found == target && *field == declaration)
            .filter_map(|(_, edge)| edge.source.id());
        let order = graph.and_then(|graph| graph.orders.get(&scope));
        self.lookup_order(flow, order, matches, MatchOrder::Unspecified)
    }

    fn lookup_order<'a, I: Iterator<Item = Ref>>(
        self,
        flow: &'a Flow<'_>,
        order: Option<&Order>,
        matches: I,
        input_order: MatchOrder,
    ) -> impl Iterator<Item = Ref> + use<'a, I> {
        let (ordered, unordered) = match order {
            Some(order) => (Some(order.sorted(flow, matches, input_order)), None),
            None => (None, Some(flow.set_iter(matches))),
        };
        ordered
            .into_iter()
            .flatten()
            .chain(unordered.into_iter().flatten())
    }

    pub(crate) fn install(self, store: &mut Store, facts: Facts) {
        if let Some(graph) = store.get_mut(self.0) {
            let root = facts.source.root;
            graph.replace(facts);
            store.installed(self.0.index, self).rows.insert(root);
        }
    }

    pub(crate) fn replace(self, flow: &mut Flow<'static>, facts: Facts) {
        let root = facts.source.root;
        let Some(graph) = flow.slot(self.0) else {
            return;
        };
        let previous = graph.rows.get(&root).map(|facts| facts.present.clone());
        let touched = flow.touched(self.0.index, self);
        touched.memberships.extend(previous.into_iter().flatten());
        touched.rows.insert(root);
        flow.replace(self.0, self, facts, Graph::replace);
    }

    pub(crate) fn find(
        self,
        flow: &mut Flow<'static>,
        scope: Key,
        owner: Option<RowRef>,
        key: Vec<KeyPart>,
    ) -> Option<RowRef> {
        let (first, second) = self.lookup(flow, scope, owner, key)?;
        let first = first.clone();
        if let Some(second) = second {
            flow.fault(Fault::new(
                FaultKind::AmbiguousLookup,
                scope.declaration(),
                vec![first.clone(), second.clone()],
            ));
        }
        Some(first)
    }

    pub(crate) fn find_unique<'a>(
        self,
        flow: &'a Flow<'_>,
        scope: Key,
        owner: Option<RowRef>,
        key: Vec<KeyPart>,
    ) -> Option<&'a RowRef> {
        let (first, second) = self.lookup(flow, scope, owner, key)?;
        second.is_none().then_some(first)
    }

    fn lookup<'a>(
        self,
        flow: &'a Flow<'_>,
        scope: Key,
        owner: Option<RowRef>,
        key: Vec<KeyPart>,
    ) -> Option<(&'a RowRef, Option<&'a RowRef>)> {
        let members = flow.slot(self.0)?.unique.get(&(scope, owner, key))?;
        let first = members
            .iter()
            .map(|member| &member.row)
            .min_by_key(|row| row.root)?;
        let second = members
            .iter()
            .map(|member| &member.row)
            .filter(|&member| member != first)
            .min_by_key(|row| row.root);
        Some((first, second))
    }

    pub(crate) fn check_all(
        self,
        flow: &Flow,
        deferred: &BTreeSet<(usize, Key)>,
        locate: impl Fn(usize, Option<Ref>) -> Option<JournalLocation>,
    ) -> Vec<(Fault, Option<JournalLocation>)> {
        let Some(graph) = flow.slot(self.0) else {
            return Vec::new();
        };
        let mut roots: Vec<_> = graph.rows.keys().collect();
        roots.sort_by_key(|root| graph.order(root));
        let mut faults = Vec::new();
        let mut unique_checked = HashSet::new();
        for root in roots {
            let first = faults.len();
            if let Some(facts) = graph.rows.get(root) {
                if let Some((slot, fault)) = &facts.missing
                    && !deferred.contains(&(self.index(), root.key))
                {
                    faults.push((fault.clone(), locate(*slot, root.id)));
                }
                for ((scope, id), edge) in &facts.references {
                    if let Some(scope) = scope
                        && let Err(fault) = graph.check_reference((*scope, *id), edge)
                        && !faults[first..]
                            .iter()
                            .any(|(previous, _)| *previous == fault)
                    {
                        faults.push((fault, locate(edge.slot, edge.source.id())));
                    }
                }
                for (key, _) in &facts.unique {
                    if !unique_checked.insert(key) {
                        continue;
                    }
                    let mut members: Vec<_> = graph.unique.get(key).into_iter().flatten().collect();
                    members.sort_by_key(|member| graph.order(&member.row.root));
                    members.dedup_by(|left, right| left.row == right.row);
                    if members.len() > 1 {
                        let fault = broken(
                            Promise::Unique,
                            key.0.declaration(),
                            members.iter().map(|member| member.row.clone()).collect(),
                        );
                        let location = members
                            .iter()
                            .filter_map(|member| locate(member.slot, member.row.id()))
                            .max_by_key(|location| location.sequence);
                        faults.push((fault, location));
                    }
                }
            }
        }
        faults
    }

    pub(crate) fn check(self, flow: &Flow, touched: &Touched) -> Result<(), Fault> {
        let Some(graph) = flow.slot(self.0) else {
            return Ok(());
        };
        let mut roots: Vec<_> = touched.rows.iter().collect();
        roots.sort_by_key(|root| graph.order(root));
        for root in roots {
            let Some(facts) = graph.rows.get(root) else {
                continue;
            };
            if let Some((_, missing)) = &facts.missing {
                return Err(missing.clone());
            }
            for ((scope, id), edge) in &facts.references {
                if let Some(scope) = scope {
                    graph.check_reference((*scope, *id), edge)?;
                }
            }
            for (key, member) in &facts.unique {
                if let Some(other) = graph
                    .unique
                    .get(key)
                    .into_iter()
                    .flatten()
                    .map(|other| &other.row)
                    .filter(|other| *other != &member.row)
                    .min_by_key(|other| other.root)
                {
                    return Err(broken(
                        Promise::Unique,
                        key.0.declaration(),
                        vec![member.row.clone(), other.clone()],
                    ));
                }
            }
        }
        let mut memberships: Vec<_> = touched.memberships.iter().collect();
        memberships.sort_by_key(|(key, id)| (graph.rank(*key), *id));
        for target in memberships {
            if !graph
                .members
                .get(&target.0)
                .is_some_and(|ids| ids.contains(&target.1))
                && let Some(edge) = graph.first_reference(*target)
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
