use std::{
    collections::{BTreeMap, HashMap},
    hash::Hash,
    ops::Bound::{Excluded, Unbounded},
};

use crate::{Ref, identity::IdentitySlots, persistence::OrderEdit, wire::BadInput};

const GAP: u64 = 1 << 32;
// Bender et al.'s tag-range thresholds, (2/T)^i for T = 5/4.
const LABEL_LIMITS: [u64; 64] = {
    let mut limits = [0; 64];
    let mut scaled = 1u128 << 64;
    let mut level = 0;
    while level < limits.len() {
        scaled = scaled * 8 / 5;
        limits[level] = (scaled >> 64) as u64;
        level += 1;
    }
    limits
};

pub(crate) trait TagIndex<I> {
    fn tag(&self, id: &I) -> Option<u64>;
    fn replace(&mut self, id: I, tag: Option<u64>) -> Option<u64>;
    fn empty_like(&self) -> Self;
}

impl<I: Eq + Hash> TagIndex<I> for HashMap<I, u64> {
    fn tag(&self, id: &I) -> Option<u64> {
        self.get(id).copied()
    }

    fn replace(&mut self, id: I, tag: Option<u64>) -> Option<u64> {
        match tag {
            Some(tag) => self.insert(id, tag),
            None => self.remove(&id),
        }
    }

    fn empty_like(&self) -> Self {
        Self::new()
    }
}

impl TagIndex<Ref> for IdentitySlots<u64> {
    fn tag(&self, id: &Ref) -> Option<u64> {
        self.get(*id).copied()
    }

    fn replace(&mut self, id: Ref, tag: Option<u64>) -> Option<u64> {
        self.replace(id, tag)
    }

    fn empty_like(&self) -> Self {
        self.empty_like()
    }
}

pub(crate) struct TaggedOrder<I, T = HashMap<I, u64>> {
    members: BTreeMap<u64, I>,
    tags: T,
    pub(super) identity_ordered: bool,
    #[cfg(test)]
    renumbered: usize,
}

impl<I: Clone + Ord + Hash> TaggedOrder<I> {
    pub(crate) fn new() -> Self {
        Self::with_index(HashMap::new())
    }

    pub(crate) fn from_members(members: Vec<I>) -> Result<Self, I> {
        let mut order = Self::new();
        order.restore(members)?;
        Ok(order)
    }

    pub(crate) fn into_members(self) -> Vec<I> {
        self.members.into_values().collect()
    }
}

impl<I: Clone + Ord, T: TagIndex<I>> TaggedOrder<I, T> {
    pub(crate) fn with_index(tags: T) -> Self {
        Self {
            members: BTreeMap::new(),
            tags,
            identity_ordered: true,
            #[cfg(test)]
            renumbered: 0,
        }
    }

    pub(crate) fn restore(&mut self, members: Vec<I>) -> Result<(), I> {
        let mut order = Self::with_index(self.tags.empty_like());
        order.identity_ordered = members.is_sorted();
        for (tag, id) in evenly_spaced(members.into_iter()) {
            if order.tags.replace(id.clone(), Some(tag)).is_some() {
                return Err(id);
            }
            order.members.insert(tag, id);
        }
        *self = order;
        Ok(())
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &I> {
        self.members.values()
    }

    pub(crate) fn tag(&self, id: &I) -> Option<u64> {
        self.tags.tag(id)
    }

    pub(super) fn successor(&self, id: &I) -> Option<&I> {
        let tag = self.tag(id)?;
        self.members
            .range((Excluded(tag), Unbounded))
            .next()
            .map(|(_, next)| next)
    }

    pub(crate) fn apply(&mut self, edit: &OrderEdit<I>) -> Result<(), BadInput> {
        let id = edit.id();
        edit.check_membership(self.tag(id).is_some())?;
        match edit {
            OrderEdit::Append { .. } => {
                let left = self.members.last_key_value().map_or(0, |(&tag, last)| {
                    self.identity_ordered &= last < id;
                    tag
                });
                self.insert_between(id.clone(), left, u64::MAX);
                Ok(())
            }
            OrderEdit::Move { before, .. } => self.place(id.clone(), before.as_ref()),
            OrderEdit::Remove { .. } => {
                self.remove(id);
                Ok(())
            }
        }
    }

    pub(super) fn remove(&mut self, id: &I) {
        if let Some(tag) = self.tags.replace(id.clone(), None) {
            self.members.remove(&tag);
        }
    }

    pub(super) fn place(&mut self, id: I, before: Option<&I>) -> Result<(), BadInput> {
        if before.is_some_and(|before| before == &id || self.tag(before).is_none()) {
            return Err(BadInput::Expected(
                "another present sequence member as destination",
            ));
        }
        if self.tag(&id).is_some() && self.successor(&id) == before {
            return Ok(());
        }
        self.identity_ordered = false;
        let right = before.and_then(|id| self.tag(id)).unwrap_or(u64::MAX);
        let left = self
            .members
            .range(..right)
            .next_back()
            .map_or(0, |(&tag, _)| tag);
        self.remove(&id);
        self.insert_between(id, left, right);
        Ok(())
    }

    fn insert_between(&mut self, id: I, left: u64, right: u64) {
        let gap = (right - left) / 2;
        let offset = if right == u64::MAX { gap.min(GAP) } else { gap };
        if offset == 0 {
            self.relabel(left, id);
        } else {
            let tag = left + offset;
            self.tags.replace(id.clone(), Some(tag));
            self.members.insert(tag, id);
        }
    }

    fn relabel(&mut self, left: u64, id: I) {
        let block = LABEL_LIMITS.iter().enumerate().find_map(|(level, &limit)| {
            let mask = u64::MAX >> (63 - level);
            let low = left & !mask;
            let high = left | mask;
            let count = self
                .members
                .range(low..=high)
                .take(usize::try_from(limit).unwrap_or(usize::MAX))
                .count() as u64;
            (count < limit).then_some((low, high))
        });
        let (low, high) = block.unwrap_or((0, u64::MAX));
        let mut members: Vec<_> = self.members.extract_if(low..=high, |_, _| true).collect();
        let at = members.partition_point(|&(tag, _)| tag <= left);
        members.insert(at, (left, id));
        let width = u128::from(high) - u128::from(low) + 1;
        let slots = members.len() as u128 + 1;
        let fallback_gap = spacing(members.len() as u64);
        for (index, (_, member)) in members.into_iter().enumerate() {
            let position = index as u64 + 1;
            let tag = if block.is_some() {
                low + (width * u128::from(position) / slots) as u64
            } else {
                position * fallback_gap
            };
            let _previous = self.tags.replace(member.clone(), Some(tag));
            #[cfg(test)]
            {
                self.renumbered += usize::from(_previous.is_some_and(|previous| previous != tag));
            }
            self.members.insert(tag, member);
        }
    }
}

fn evenly_spaced<I>(members: impl ExactSizeIterator<Item = I>) -> impl Iterator<Item = (u64, I)> {
    let gap = spacing(members.len() as u64);
    (1..)
        .zip(members)
        .map(move |(position, id)| (position * gap, id))
}

fn spacing(member_count: u64) -> u64 {
    member_count
        .checked_add(1)
        .map_or(0, |slots| GAP.min(u64::MAX / slots))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_into_a_full_gap_retags_the_sequence() {
        let mut order = TaggedOrder::new();
        for id in 1..=34 {
            order.apply(&OrderEdit::Append { id }).unwrap();
        }
        let first_tag = order.tag(&1);
        for id in 3..=34 {
            order
                .apply(&OrderEdit::Move {
                    id,
                    before: Some(2),
                })
                .unwrap();
        }
        assert_eq!(order.tag(&2).unwrap() - order.tag(&34).unwrap(), 1);
        assert_eq!(order.tag(&1), first_tag);
        let anchor_tag = order.tag(&2);
        let predecessor_tag = order.tag(&34);
        order
            .apply(&OrderEdit::Move {
                id: 1,
                before: Some(2),
            })
            .unwrap();
        assert_eq!(order.tag(&2), anchor_tag);
        assert_ne!(order.tag(&34), predecessor_tag);
        assert_eq!(
            order.into_members(),
            (3..=34).chain([1, 2]).collect::<Vec<_>>()
        );
    }

    #[test]
    fn rotating_a_prefix_stays_within_the_relabel_budget() {
        const MEMBERS: usize = 1_024;
        const MOVES: usize = 10_000;
        let mut expected: Vec<_> = (0..MEMBERS).collect();
        let mut order = TaggedOrder::from_members(expected.clone()).unwrap();
        for _ in 0..1_523 {
            order
                .apply(&OrderEdit::Move {
                    id: expected[MEMBERS - 1],
                    before: Some(expected[0]),
                })
                .unwrap();
            expected.rotate_right(1);
        }
        let before = order.renumbered;
        for _ in 0..MOVES {
            order
                .apply(&OrderEdit::Move {
                    id: expected[511],
                    before: Some(expected[0]),
                })
                .unwrap();
            expected[..512].rotate_right(1);
        }
        let relabeled = order.renumbered - before;
        assert!(
            relabeled > 0 && relabeled <= 2 * MOVES * MEMBERS.ilog2() as usize,
            "{relabeled} tags changed"
        );
        assert!(order.renumbered <= 2 * (1_523 + MOVES) * MEMBERS.ilog2() as usize);
        assert_eq!(order.into_members(), expected);
    }

    #[test]
    fn alternating_moves_stay_within_the_relabel_budget() {
        const MEMBERS: usize = 100_000;
        const MOVES: usize = 10_000;
        let mut order = TaggedOrder::from_members((0..MEMBERS).collect()).unwrap();
        let [a, b, anchor] = [49_998, 49_999, 50_000];
        for id in [a, b].into_iter().cycle().take(MOVES) {
            order
                .apply(&OrderEdit::Move {
                    id,
                    before: Some(anchor),
                })
                .unwrap();
            assert_eq!(order.successor(&id), Some(&anchor));
        }
        let relabeled = order.renumbered;
        assert!(
            relabeled > 0 && relabeled <= 2 * MOVES * MEMBERS.ilog2() as usize,
            "{relabeled} tags changed"
        );
        assert!(order.into_members().into_iter().eq(0..MEMBERS));
    }

    #[test]
    fn appending_keeps_every_existing_tag() {
        let mut order = TaggedOrder::new();
        for id in 1..=100_000 {
            order.apply(&OrderEdit::Append { id }).unwrap();
            assert_eq!(order.tag(&id), Some(id * GAP));
        }
        assert_eq!(order.renumbered, 0);
        assert!(order.into_members().into_iter().eq(1..=100_000));
    }

    #[test]
    fn a_restored_sequence_leaves_room_for_appends() {
        let mut order = TaggedOrder::from_members((1..=10_000).collect()).unwrap();
        let first = 9_999;
        order
            .apply(&OrderEdit::Move {
                id: first,
                before: Some(1),
            })
            .unwrap();
        assert_eq!(order.tag(&first), Some(GAP / 2));
        for id in 10_001..=20_000 {
            order.apply(&OrderEdit::Append { id }).unwrap();
        }
        assert_eq!(order.tag(&first), Some(GAP / 2));
        assert_eq!(order.tag(&20_000), Some(20_000 * GAP));
    }

    #[test]
    fn spacing_splits_the_range_when_a_full_gap_per_member_would_overflow() {
        let member_count = u64::MAX / GAP + 1;
        assert_eq!(spacing(member_count - 2), GAP);
        assert_eq!(spacing(member_count), GAP - 1);
    }
}
