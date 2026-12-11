use std::sync::Arc;

use crate::{Facts, Flow, Key, KeyPart, Ref, Relations, RowRef, Store, flow::Slot};

type Collect = Box<dyn Fn(&Flow, Ref, &mut Facts) + Send + Sync>;
type Remove = Arc<dyn Fn(&mut Flow<'static>, Ref) + Send + Sync>;

struct Source {
    slot: usize,
    collect: Collect,
    remove: Option<Remove>,
}

/// A set's shared facts for each member and its subsets.
#[derive(Clone, Copy)]
pub struct Members {
    pub(crate) relations: Relations,
    pub(crate) key: Key,
    sources: Slot<Vec<Source>>,
    parent: Option<Key>,
}

impl Members {
    pub fn implicit(store: &mut Store, relations: Relations, key: Key) -> Self {
        Self::new(store, relations, key, None)
    }

    pub(crate) fn new(
        store: &mut Store,
        relations: Relations,
        key: Key,
        parent: Option<Key>,
    ) -> Self {
        Self {
            relations,
            key,
            sources: store.slot(vec![]),
            parent,
        }
    }

    pub(crate) fn register(
        self,
        store: &mut Store,
        slot: usize,
        collect: impl Fn(&Flow, Ref, &mut Facts) + Send + Sync + 'static,
        remove: Option<Remove>,
    ) {
        if let Some(sources) = store.get_mut(self.sources) {
            sources.push(Source {
                slot,
                collect: Box::new(collect),
                remove,
            });
        }
    }

    pub(crate) fn subset(self, facts: &mut Facts, key: Key, id: Ref) {
        facts.member_of(key);
        if let Some(parent) = self.parent {
            facts.set_member(parent, id, key.declaration());
        }
    }

    pub(crate) fn find(
        self,
        flow: &mut Flow<'static>,
        key: Key,
        parts: Vec<KeyPart>,
    ) -> Option<Ref> {
        self.relations.find(flow, key, None, parts)?.id()
    }

    pub(crate) fn refresh(self, flow: &mut Flow<'static>, id: Ref) {
        let mut facts = Facts::new(RowRef::row(self.key, id), self.sources.index);
        if let Some(sources) = flow.slot(self.sources) {
            for source in sources {
                facts.slot = source.slot;
                (source.collect)(flow, id, &mut facts);
            }
        }
        self.relations.replace(flow, facts);
    }

    pub(crate) fn remove_subsets(self, flow: &mut Flow<'static>, id: Ref) {
        let removals: Vec<_> = flow
            .slot(self.sources)
            .into_iter()
            .flatten()
            .filter_map(|source| source.remove.clone())
            .collect();
        for remove in removals {
            remove(flow, id);
        }
    }
}
