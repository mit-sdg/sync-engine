use std::collections::{BTreeMap, BTreeSet};

use crate::{Ref, flow::Slots};

/// A position in the current flow's undo log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    namespace: u32,
    flow: u64,
    len: usize,
    prefix: usize,
}

type Restore = Box<dyn FnOnce(&mut Slots<'static>) + Send + Sync>;

struct Undo {
    restore: Option<Restore>,
    address: Option<(usize, Option<Ref>)>,
    #[cfg(debug_assertions)]
    write: Option<crate::siblings::Write>,
    revision: usize,
    #[cfg(debug_assertions)]
    relation: usize,
}

#[derive(Default)]
pub(crate) struct UndoLog {
    changes: Vec<Undo>,
    flow: u64,
    revision: usize,
}

impl UndoLog {
    pub(crate) fn begin(&mut self) {
        self.flow = self.flow.wrapping_add(1);
        self.revision = 0;
    }

    pub(crate) fn mark(&self, namespace: u32) -> Mark {
        Mark {
            namespace,
            flow: self.flow,
            len: self.changes.len(),
            prefix: self.prefix(self.changes.len()),
        }
    }

    fn prefix(&self, len: usize) -> usize {
        len.checked_sub(1)
            .and_then(|index| self.changes.get(index))
            .map_or(0, |change| change.revision)
    }

    fn valid(&self, namespace: u32, mark: Mark) -> bool {
        mark.namespace == namespace
            && mark.flow == self.flow
            && mark.len <= self.changes.len()
            && mark.prefix == self.prefix(mark.len)
    }

    pub(crate) fn push(
        &mut self,
        restore: Restore,
        _relation: usize,
        address: (usize, Option<Ref>),
    ) {
        self.revision = self.revision.wrapping_add(1);
        self.changes.push(Undo {
            restore: Some(restore),
            address: Some(address),
            #[cfg(debug_assertions)]
            write: None,
            revision: self.revision,
            #[cfg(debug_assertions)]
            relation: _relation,
        });
    }

    pub(crate) fn undo_to(&mut self, slots: &mut Slots<'static>, namespace: u32, mark: Mark) {
        if self.valid(namespace, mark) {
            self.rollback(slots, mark.len);
        }
    }

    #[cfg(debug_assertions)]
    pub(crate) fn wrote_between(
        &self,
        namespace: u32,
        start: Mark,
        end: Mark,
        relation: usize,
    ) -> bool {
        self.valid(namespace, start)
            && self.valid(namespace, end)
            && self
                .changes
                .get(start.len..end.len)
                .is_some_and(|changes| changes.iter().any(|change| change.relation == relation))
    }

    #[cfg(debug_assertions)]
    pub(crate) fn note(&mut self, write: crate::siblings::Write) {
        self.revision = self.revision.wrapping_add(1);
        self.changes.push(Undo {
            restore: None,
            address: None,
            write: Some(write),
            revision: self.revision,
            relation: usize::MAX,
        });
    }

    #[cfg(debug_assertions)]
    pub(crate) fn writes_since(&self, namespace: u32, start: Mark) -> Vec<crate::siblings::Write> {
        if !self.valid(namespace, start) {
            return Vec::new();
        }
        self.changes[start.len..]
            .iter()
            .filter_map(|change| change.write.clone())
            .collect()
    }

    pub(crate) fn rollback(&mut self, slots: &mut Slots<'static>, len: usize) {
        while self.changes.len() > len {
            if let Some(change) = self.changes.pop()
                && let Some(restore) = change.restore
            {
                restore(slots);
            }
        }
    }

    pub(crate) fn written(&self) -> BTreeMap<usize, BTreeSet<Option<Ref>>> {
        let mut written = BTreeMap::<_, BTreeSet<_>>::new();
        for (slot, id) in self.changes.iter().filter_map(|entry| entry.address) {
            written.entry(slot).or_default().insert(id);
        }
        written
    }

    pub(crate) fn clear(&mut self) {
        self.changes.clear();
    }
}
