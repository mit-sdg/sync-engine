use std::collections::BTreeMap;

use crate::{Ref, flow::Slots, persistence::OrderEdit};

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
    write: Option<(usize, Write)>,
    #[cfg(debug_assertions)]
    sibling_write: Option<crate::siblings::Write>,
    revision: usize,
    #[cfg(debug_assertions)]
    relation: usize,
}

pub(crate) enum Write {
    Slot,
    Row { id: Ref, was_present: bool },
    Order(OrderEdit<Ref>),
}

#[derive(Default)]
pub(crate) struct SlotWrites {
    pub(crate) rows: BTreeMap<Ref, bool>,
    pub(crate) edits: Vec<OrderEdit<Ref>>,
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

    pub(crate) fn push(&mut self, restore: Restore, _relation: usize, slot: usize, write: Write) {
        self.revision = self.revision.wrapping_add(1);
        self.changes.push(Undo {
            restore: Some(restore),
            write: Some((slot, write)),
            #[cfg(debug_assertions)]
            sibling_write: None,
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
            write: None,
            sibling_write: Some(write),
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
            .filter_map(|change| change.sibling_write.clone())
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

    pub(crate) fn wrote(&self, slot: usize) -> bool {
        self.changes.iter().any(|change| {
            change
                .write
                .as_ref()
                .is_some_and(|(index, _)| *index == slot)
        })
    }

    pub(crate) fn written(&self) -> BTreeMap<usize, SlotWrites> {
        let mut written = BTreeMap::<_, SlotWrites>::new();
        for (slot, write) in self.changes.iter().filter_map(|entry| entry.write.as_ref()) {
            let slot = written.entry(*slot).or_default();
            match write {
                Write::Slot => {}
                Write::Row { id, was_present } => {
                    slot.rows.entry(*id).or_insert(*was_present);
                }
                Write::Order(edit) => slot.edits.push(*edit),
            }
        }
        written
    }

    pub(crate) fn clear(&mut self) {
        self.changes.clear();
    }
}
