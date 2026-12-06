use std::rc::Rc;

use crate::{Facts, Flow, Key, Ref, Relations, RowRef, Store, flow::Slot};

pub type CollectRow<T> = Box<dyn Fn(&T, &Flow, Ref, &mut Facts)>;

type Collect = Box<dyn Fn(&Flow, Ref, &mut Facts)>;
type Remove = Rc<dyn Fn(&mut Flow, Ref)>;

struct Source {
    collect: Collect,
    remove: Option<Remove>,
}

/// A set's shared facts for each member and its subsets.
#[derive(Clone, Copy)]
pub struct Members {
    pub(crate) relations: Relations,
    pub(crate) key: Key,
    sources: Slot<Vec<Source>>,
}

impl Members {
    pub fn new(store: &mut Store, relations: Relations, key: Key) -> Self {
        Self {
            relations,
            key,
            sources: store.slot(vec![]),
        }
    }

    pub(crate) fn register(
        self,
        store: &mut Store,
        collect: impl Fn(&Flow, Ref, &mut Facts) + 'static,
        remove: Option<Remove>,
    ) {
        if let Some(sources) = store.get_mut(self.sources) {
            sources.push(Source {
                collect: Box::new(collect),
                remove,
            });
        }
    }

    pub(crate) fn refresh(self, flow: &mut Flow, id: Ref) {
        let mut facts = Facts::new(RowRef::row(self.key, id));
        if let Some(sources) = flow.slot(self.sources) {
            for source in sources {
                (source.collect)(flow, id, &mut facts);
            }
        }
        self.relations.replace(flow, facts);
    }

    pub(crate) fn remove_subsets(self, flow: &mut Flow, id: Ref) {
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
