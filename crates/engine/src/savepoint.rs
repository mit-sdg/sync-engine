use crate::flow::Slots;

/// A position in the current flow's undo log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    namespace: u32,
    flow: u64,
    len: usize,
    prefix: usize,
}

type Restore = Box<dyn FnOnce(&mut Slots)>;

struct Undo {
    restore: Restore,
    revision: usize,
    #[cfg(debug_assertions)]
    relation: usize,
}

#[derive(Default)]
pub(crate) struct Journal {
    changes: Vec<Undo>,
    flow: u64,
    revision: usize,
}

impl Journal {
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

    pub(crate) fn push(&mut self, restore: Restore, _relation: usize) {
        self.revision = self.revision.wrapping_add(1);
        self.changes.push(Undo {
            restore,
            revision: self.revision,
            #[cfg(debug_assertions)]
            relation: _relation,
        });
    }

    pub(crate) fn undo_to(&mut self, slots: &mut Slots, namespace: u32, mark: Mark) {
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

    pub(crate) fn rollback(&mut self, slots: &mut Slots, len: usize) {
        while self.changes.len() > len {
            if let Some(change) = self.changes.pop() {
                (change.restore)(slots);
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        self.changes.clear();
    }
}
